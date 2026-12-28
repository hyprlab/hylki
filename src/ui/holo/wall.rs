//! All the messages of the list at once, side by side on a wall in the room:
//! where each tile hangs, how the sheets of the stack fly to theirs and back,
//! and how the wall is scrolled. No drawing here.
//!
//! However long the list is, only the tiles in view and a few rows round them
//! are ever known.

use std::collections::HashMap;
use std::ops::Range;

use super::camera::{smooth, Layout, Pose, Rect};
use super::page::Page;
use super::scene::{ease, hump, spring, toward, Key, Placed};

/// The way onto the wall and the way back, in milliseconds.
const OPEN_MS: f32 = 900.0;
const CLOSE_MS: f32 = 680.0;
/// How long a tile takes to light up, and to go out again.
const LIGHT_MS: f32 = 170.0;
const FADE_MS: f32 = 300.0;
/// How stiff the scrolling is.
const PULL: f32 = 15.0;
/// The most of a way that is seen to be scrolled, in heights of the window,
/// and how far round it the tiles are known.
const FARTHEST: f32 = 0.7;
pub(super) const BEYOND: f32 = 0.8;
/// How far from where it was a message is looked for on a list that changed.
const NUDGED: usize = 6;
/// The part of the way the farthest tile waits for the open message's.
const LATEST: f32 = 0.36;

/// How the tiles are laid out in a window.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Plan {
    pub(super) columns: usize,
    pub(super) tile: (f32, f32),
    gap: f32,
    left: f32,
    top: f32,
    bottom: f32,
    width: f32,
    height: f32,
}

impl Plan {
    pub(super) fn new(width: f32, height: f32) -> Self {
        let wide = width >= 860.0;
        // The controls stand at the right, or under the tiles.
        let side = if wide { 132.0 } else { 14.0 };
        let gap = if wide { 26.0 } else { 14.0 };
        let ideal = (width * 0.15).clamp(150.0, 260.0);
        let room = (width - 2.0 * side).max(80.0);
        let columns = (((room + gap) / (ideal + gap)).round() as usize).max(2);
        let w = ((room - gap * (columns - 1) as f32) / columns as f32).floor();
        Self {
            columns,
            tile: (w, (w * 1.12).round()),
            gap,
            left: side,
            top: if wide { 78.0 } else { 66.0 },
            bottom: if wide { 48.0 } else { 134.0 },
            width,
            height,
        }
    }

    /// From one row to the next.
    fn row(&self) -> f32 {
        self.tile.1 + self.gap
    }

    fn rows(&self, total: usize) -> usize {
        total.div_ceil(self.columns)
    }

    /// How far the wall can be scrolled.
    pub(super) fn most(&self, total: usize) -> f64 {
        let all = f64::from(self.top + self.bottom - self.gap) + self.rows(total) as f64 * f64::from(self.row());
        (all - f64::from(self.height)).max(0.0)
    }

    /// How far an arrow scrolls: as many whole rows as the window shows.
    fn windowful(&self) -> f64 {
        let clear = self.height - self.top - self.bottom + self.gap;
        f64::from((clear / self.row()).floor().max(1.0) * self.row())
    }

    /// Where `index` hangs with the wall scrolled by `scroll`, before it is
    /// bent.
    fn rect(&self, index: usize, scroll: f64) -> Rect {
        let (row, column) = (index / self.columns, index % self.columns);
        let y = f64::from(self.top) + row as f64 * f64::from(self.row()) - scroll;
        let x = self.left + column as f32 * (self.tile.0 + self.gap);
        Rect::new(x, y as f32, self.tile.0, self.tile.1)
    }

    /// The scroll that has `index` in the middle.
    fn centered(&self, index: usize, total: usize) -> f64 {
        let rect = self.rect(index, 0.0);
        let middle = f64::from(rect.y) + f64::from(self.tile.1) / 2.0;
        // The part of the window that is clear of the buttons.
        let clear = f64::from(self.top + self.height - self.bottom) / 2.0;
        (middle - clear).clamp(0.0, self.most(total))
    }

    /// Those that show. Bent back, one is still in the window for a while
    /// after its place on the wall has left it.
    pub(super) fn showing(&self, scroll: f64, total: usize) -> Range<usize> {
        self.visible(scroll, total, 0.16 * self.height)
    }

    /// The tiles in view, and those `beyond` so many pixels of it.
    pub(super) fn visible(&self, scroll: f64, total: usize, beyond: f32) -> Range<usize> {
        let row = f64::from(self.row());
        let from = ((scroll - f64::from(self.top + beyond + self.tile.1)) / row).floor().max(0.0) as usize;
        let to = ((scroll + f64::from(self.height + beyond - self.top)) / row).ceil().max(0.0) as usize;
        (from * self.columns).min(total)..(to * self.columns).min(total)
    }

    /// The wall bends away at its edges. A tile is solid all the way out of
    /// the window.
    fn pose(&self, rect: &Rect) -> Pose {
        let u = (rect.x + rect.w / 2.0) / self.width * 2.0 - 1.0;
        let v = ((rect.y + rect.h / 2.0) / self.height * 2.0 - 1.0).clamp(-2.0, 2.0);
        Pose {
            z: -50.0 * u * u - 80.0 * v * v,
            turn: 0.15 * u,
            tilt: -0.24 * v,
            alpha: 1.0,
            ..Pose::default()
        }
    }
}

/// A message of the list as far as it is known here.
pub(super) struct Tile {
    pub(super) key: Key,
    pub(super) page: Page,
}

#[derive(Default)]
pub(super) struct Wall {
    /// Whether it is up or on its way there, and how far of it.
    up: bool,
    at: f32,
    /// Whether the app keeps telling what is on the list.
    pub(super) told: bool,
    pub(super) total: usize,
    /// Where on the list the open message is.
    pub(super) open: usize,
    tiles: HashMap<usize, Tile>,
    places: HashMap<Key, usize>,
    pub(super) scroll: f64,
    speed: f32,
    target: f64,
    /// The tile under the pointer or the keyboard, and how brightly each
    /// one is lit that is.
    pub(super) over: Option<usize>,
    lit: HashMap<usize, f32>,
}

impl Wall {
    pub(super) fn is_up(&self) -> bool {
        self.up
    }

    /// Whether any of it shows.
    pub(super) fn shows(&self) -> bool {
        self.up || self.at > 0.0
    }

    /// How far it has come up, 0 to 1.
    pub(super) fn shown(&self) -> f32 {
        smooth(0.0, 1.0, self.at)
    }

    pub(super) fn flying(&self) -> bool {
        self.at != f32::from(u8::from(self.up))
    }

    pub(super) fn raise(&mut self, plan: &Plan) {
        self.up = true;
        self.jump_to(self.open, plan);
    }

    pub(super) fn lower(&mut self) {
        self.up = false;
        self.over = None;
    }

    /// Everything where it is going, at once.
    pub(super) fn finish(&mut self) {
        self.at = f32::from(u8::from(self.up));
        (self.scroll, self.speed) = (self.target, 0.0);
    }

    /// The list as it is now: how long, and which message is open. `key_at`
    /// says what is where on it, so that tiles of another are let go.
    pub(super) fn tell(&mut self, total: usize, open: Option<usize>, plan: &Plan, key_at: impl Fn(usize) -> Option<Key>) -> bool {
        let before = self.tiles.len();
        let mut changed = self.total != total;
        // One a few places from where it was is still known: another was
        // taken off the list above it, or put on.
        let is_at = |i: usize, key: Key| key_at(i) == Some(key);
        for (i, tile) in std::mem::take(&mut self.tiles) {
            let to = (0..=NUDGED).flat_map(|n| [i.checked_sub(n), Some(i + n)]).flatten().find(|to| is_at(*to, tile.key));
            if let Some(to) = to {
                changed |= to != i;
                self.tiles.insert(to, tile);
            }
        }
        changed |= self.tiles.len() != before;
        if changed {
            self.places = self.tiles.iter().map(|(i, t)| (t.key, *i)).collect();
            self.over = self.over.filter(|i| *i < total);
        }
        self.total = total;
        if let Some(open) = open.filter(|o| *o != self.open) {
            self.open = open;
            changed = true;
        }
        self.scroll_to(self.target, plan);
        changed
    }

    pub(super) fn add(&mut self, index: usize, tile: Tile) {
        self.places.insert(tile.key, index);
        self.tiles.insert(index, tile);
    }

    pub(super) fn tile(&self, index: usize) -> Option<&Tile> {
        self.tiles.get(&index)
    }

    pub(super) fn place_of(&self, key: Key) -> Option<usize> {
        self.places.get(&key).copied()
    }

    /// Forget the tiles out of all `ranges`.
    pub(super) fn keep(&mut self, ranges: &[Range<usize>]) {
        let keeps = |i: usize| ranges.iter().any(|r| r.contains(&i));
        if self.tiles.keys().any(|i| !keeps(*i)) {
            self.tiles.retain(|i, _| keeps(*i));
            self.places.retain(|_, i| keeps(*i));
        }
    }

    /// The messages known, and where each is on the list.
    pub(super) fn known(&self) -> Vec<(Key, usize)> {
        self.places.iter().map(|(k, i)| (*k, *i)).collect()
    }

    pub(super) fn key_at(&self, index: usize) -> Option<Key> {
        self.tiles.get(&index).map(|t| t.key)
    }

    // ---- Scrolling ----

    pub(super) fn target(&self) -> f64 {
        self.target
    }

    /// Where the scrolling ends, or before it is up, where it will come up.
    pub(super) fn rests_at(&self, plan: &Plan) -> f64 {
        if self.shows() { self.target } else { plan.centered(self.open, self.total) }
    }

    pub(super) fn scroll_to(&mut self, to: f64, plan: &Plan) {
        self.target = to.clamp(0.0, plan.most(self.total));
        // Of a long way only the end is gone, through tiles that are known.
        let far = f64::from(FARTHEST * plan.height);
        self.scroll = self.scroll.clamp(self.target - far, self.target + far);
    }

    /// Whether there is more of it up, for -1, or down the wall, for 1.
    pub(super) fn leads(&self, way: i32, plan: &Plan) -> bool {
        // Less than a pixel is not worth a click.
        if way < 0 { self.target > 1.0 } else { self.target < plan.most(self.total) - 1.0 }
    }

    /// Go on by a windowful, up or down.
    pub(super) fn turn(&mut self, way: i32, plan: &Plan) {
        self.scroll_to(self.target + f64::from(way) * plan.windowful(), plan);
    }

    /// Have `index` in the middle at once.
    pub(super) fn jump_to(&mut self, index: usize, plan: &Plan) {
        self.scroll_to(plan.centered(index, self.total), plan);
        (self.scroll, self.speed) = (self.target, 0.0);
    }

    /// Scroll no farther than it takes for `index` to be wholly in view.
    pub(super) fn show(&mut self, index: usize, plan: &Plan) {
        let rect = plan.rect(index, 0.0);
        let bottom = f64::from(rect.y + rect.h + plan.bottom - plan.height);
        let top = f64::from(rect.y - plan.top);
        self.scroll_to(self.target.max(bottom).min(top), plan);
    }

    /// The tile a key leads to from the one it is on.
    pub(super) fn step_from(&self, columns: i64, rows: i64, plan: &Plan) -> Option<usize> {
        let last = self.total.checked_sub(1)? as i64;
        let Some(over) = self.over else { return Some(self.open.min(last as usize)) };
        let to = over as i64 + columns + rows * plan.columns as i64;
        // Past the last row's end is the last one; past the first it stays.
        Some(if to < 0 { over } else { to.min(last) as usize })
    }

    // ---- Moving ----

    /// One frame of `ms`. Whether anything has another place or light now.
    pub(super) fn step(&mut self, ms: f32) -> bool {
        let to = f32::from(u8::from(self.up));
        let mut changed = toward(&mut self.at, to, ms / if self.up { OPEN_MS } else { CLOSE_MS });
        if self.scroll != self.target {
            // By how far it has to go: the wall can be longer than a float
            // counts in parts of a pixel.
            let mut left = (self.scroll - self.target) as f32;
            spring(&mut left, &mut self.speed, 0.0, PULL, ms / 1000.0);
            if left.abs() < 0.2 && self.speed.abs() < 4.0 {
                (left, self.speed) = (0.0, 0.0);
            }
            self.scroll = self.target + f64::from(left);
            changed = true;
        }
        if let Some(over) = self.over {
            self.lit.entry(over).or_insert(0.0);
        }
        for (index, lit) in &mut self.lit {
            let on = self.over == Some(*index);
            changed |= toward(lit, f32::from(u8::from(on)), ms / if on { LIGHT_MS } else { FADE_MS });
        }
        self.lit.retain(|i, lit| *lit > 0.0 || self.over == Some(*i));
        changed
    }

    pub(super) fn moving(&self) -> bool {
        self.flying() || self.scroll != self.target
    }

    pub(super) fn light(&self, index: usize) -> f32 {
        self.lit.get(&index).map_or(0.0, |l| smooth(0.0, 1.0, *l))
    }

    /// How far a tile has come of its way, the open message's first and the
    /// others by how far from that they are.
    pub(super) fn come(&self, index: usize, plan: &Plan) -> f32 {
        let part = |i: usize| ((i / plan.columns) as f32, (i % plan.columns) as f32);
        let ((r, c), (r0, c0)) = (part(index), part(self.open));
        let wait = ((r - r0).hypot(c - c0) * 0.055).min(LATEST);
        ease(((self.at - wait) / (1.0 - LATEST)).clamp(0.0, 1.0))
    }

    /// Where a tile hangs, a little nearer when it is lit.
    pub(super) fn hangs(&self, index: usize, plan: &Plan) -> Placed {
        let mut rect = plan.rect(index, self.scroll);
        let mut pose = plan.pose(&rect);
        let lit = self.light(index);
        let more = (rect.w * 0.05 * lit, rect.h * 0.05 * lit);
        rect = Rect::new(rect.x - more.0, rect.y - more.1, rect.w + 2.0 * more.0, rect.h + 2.0 * more.1);
        pose.z += 46.0 * lit;
        pose.tilt *= 1.0 - 0.8 * lit;
        pose.turn *= 1.0 - 0.8 * lit;
        Placed { rect, pose, paper: 1.0 }
    }

    /// A sheet of the stack on its way from there to its tile.
    pub(super) fn fly(&self, from: &Placed, index: usize, plan: &Plan) -> Placed {
        let to = self.hangs(index, plan);
        let t = self.come(index, plan);
        let l = |a: f32, b: f32| a + (b - a) * t;
        let (a, b) = (&from.pose, &to.pose);
        Placed {
            rect: from.rect.lerp(&to.rect, t),
            pose: Pose {
                z: l(a.z, b.z) + 90.0 * hump(t),
                dy: 0.0,
                tilt: l(a.tilt, b.tilt) - 0.16 * hump(t),
                turn: l(a.turn, b.turn),
                roll: l(a.roll, b.roll),
                bend: l(a.bend, b.bend) + 16.0 * hump(t),
                alpha: l(a.alpha, b.alpha),
                fog: l(a.fog, b.fog),
                blur: l(a.blur, b.blur),
            },
            paper: from.paper,
        }
    }

    /// A tile that has no sheet in the stack: up out of the depth.
    pub(super) fn rise(&self, index: usize, plan: &Plan) -> Placed {
        let mut placed = self.hangs(index, plan);
        let t = self.come(index, plan);
        placed.rect.y += 130.0 * (1.0 - t);
        placed.pose.z -= 1300.0 * (1.0 - t);
        placed.pose.tilt += 0.45 * (1.0 - t);
        placed.pose.alpha *= smooth(0.10, 0.75, t);
        placed
    }

    /// The tile at a point of the window.
    pub(super) fn pick(&self, layout: &Layout, plan: &Plan, x: f32, y: f32) -> Option<usize> {
        let on = |i: &usize| {
            let placed = self.hangs(*i, plan);
            placed.pose.alpha > 0.3 && layout.project_rect(&placed.rect, placed.pose.z).contains(x, y)
        };
        // The one lit stands before the others.
        self.over.filter(on).or_else(|| plan.visible(self.scroll, self.total, 0.0).find(on))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn wall(total: usize, open: usize, plan: &Plan) -> Wall {
        let mut wall = Wall::default();
        wall.tell(total, Some(open), plan, |_| None);
        wall.raise(plan);
        wall.finish();
        wall
    }

    const SIZES: [(f32, f32); 5] = [(1400.0, 900.0), (2560.0, 1440.0), (860.0, 600.0), (420.0, 800.0), (360.0, 300.0)];

    /// Neither see-through nor hazy, and none comes up out of nowhere at an
    /// edge: the last to be drawn is out of the window.
    #[test]
    fn tiles_are_solid_until_they_have_left() {
        for (w, h) in SIZES {
            let (plan, layout) = (Plan::new(w, h), Layout::new(w, h).before_wall(1.0));
            let mut wall = Wall::default();
            wall.total = 400;
            for scroll in [0.0, 333.0, 1000.0, 2222.0] {
                wall.scroll = scroll;
                let shows = plan.showing(scroll, wall.total);
                for index in 0..wall.total {
                    let placed = wall.hangs(index, &plan);
                    assert_eq!((placed.pose.alpha, placed.pose.fog), (1.0, 0.0));
                    let seen = layout.project_rect(&placed.rect, placed.pose.z);
                    let near = index + 2 * plan.columns >= shows.start && index < shows.end + 2 * plan.columns;
                    if near && !shows.contains(&index) {
                        assert!(seen.y >= h || seen.y + seen.h <= 0.0, "{w}x{h} {index}: {seen:?}");
                    }
                }
            }
        }
    }

    #[test]
    fn the_tiles_fit_the_window_side_by_side() {
        for (w, h) in SIZES {
            let plan = Plan::new(w, h);
            let row: Vec<Rect> = (0..plan.columns).map(|i| plan.rect(i, 0.0)).collect();
            assert!(row[0].x >= 0.0 && row.last().is_some_and(|r| r.x + r.w <= w), "{w}x{h}");
            assert!(row.windows(2).all(|r| r[0].x + r[0].w < r[1].x), "{w}x{h}");
            assert!(plan.tile.0 > 100.0, "{w}x{h}: {:?}", plan.tile);
        }
    }

    /// The open message is in view as the wall comes up, in a list of any
    /// length, and so is the last one with the wall scrolled to its end.
    #[test]
    fn every_message_can_be_scrolled_to() {
        for (w, h) in SIZES {
            let plan = Plan::new(w, h);
            for total in [1, 7, 40, 200_001] {
                for open in [0, total / 2, total - 1] {
                    let mut wall = wall(total, open, &plan);
                    assert!(plan.visible(wall.scroll, total, 0.0).contains(&open));
                    let middle = plan.rect(open, wall.scroll);
                    let y = middle.y + middle.h / 2.0;
                    assert!(y > 0.0 && y < h, "{w}x{h} {open} of {total}: {y}");
                    wall.scroll_to(f64::INFINITY, &plan);
                    wall.finish();
                    let last = plan.rect(total - 1, wall.scroll);
                    assert!(last.y + last.h <= h, "{w}x{h}: {last:?}");
                }
            }
        }
    }

    /// However far it goes, what shows on the way is among what is asked
    /// for where it ends.
    #[test]
    fn a_long_way_is_not_scrolled_through_the_unknown() {
        for (w, h) in SIZES {
            let plan = Plan::new(w, h);
            let mut wall = wall(200_000, 0, &plan);
            wall.scroll_to(f64::INFINITY, &plan);
            let known = plan.visible(wall.target(), wall.total, BEYOND * h);
            while wall.moving() {
                let seen = plan.visible(wall.scroll, wall.total, 0.0);
                assert!(known.start <= seen.start && seen.end <= known.end, "{w}x{h}");
                wall.step(16.0);
            }
        }
    }

    #[test]
    fn only_what_is_near_is_asked_for() {
        let plan = Plan::new(1400.0, 900.0);
        let wall = wall(20_000, 9_000, &plan);
        let seen = plan.visible(wall.scroll, wall.total, 0.0);
        assert!(seen.len() < 40 && seen.contains(&9_000));
        for i in seen.start.saturating_sub(30)..seen.end + 30 {
            let r = plan.rect(i, wall.scroll);
            if r.y < 900.0 && r.y + r.h > 0.0 {
                assert!(seen.contains(&i));
            }
        }
    }

    #[test]
    fn the_pointer_finds_the_tile_it_is_on() {
        let plan = Plan::new(1400.0, 900.0);
        let layout = Layout { vanish: (700.0, 450.0), ..Layout::new(1400.0, 900.0) };
        let mut wall = wall(500, 250, &plan);
        for i in plan.visible(wall.scroll, 500, 0.0) {
            let placed = wall.hangs(i, &plan);
            let r = layout.project_rect(&placed.rect, placed.pose.z);
            let (x, y) = (r.x + r.w / 2.0, r.y + r.h / 2.0);
            if y > 0.0 && y < 900.0 && placed.pose.alpha > 0.3 {
                assert_eq!(wall.pick(&layout, &plan, x, y), Some(i));
                // Lit, it does not move out from under the pointer.
                wall.over = Some(i);
                for _ in 0..30 {
                    wall.step(16.0);
                }
                for (x, y) in [(r.x + 1.0, r.y + 1.0), (r.x + r.w - 1.0, r.y + r.h - 1.0)] {
                    assert_eq!(wall.pick(&layout, &plan, x, y), Some(i));
                }
                wall.over = None;
            }
        }
    }

    #[test]
    fn it_comes_from_the_stack_and_goes_back_there() {
        let plan = Plan::new(1400.0, 900.0);
        let mut wall = Wall::default();
        wall.tell(100, Some(3), &plan, |_| None);
        wall.raise(&plan);
        let from = Placed { rect: Rect::new(270.0, 189.0, 860.0, 653.0), pose: Pose { alpha: 1.0, ..Pose::default() }, paper: 1.0 };
        assert_eq!(wall.fly(&from, 3, &plan).rect, from.rect);
        assert_eq!(wall.rise(50, &plan).pose.alpha, 0.0);
        wall.step(300.0);
        assert!(wall.come(3, &plan) > wall.come(4, &plan) && wall.come(4, &plan) > wall.come(25, &plan));
        wall.step(2000.0);
        assert!(!wall.flying() && wall.shown() == 1.0);
        assert_eq!(wall.fly(&from, 20, &plan).rect, wall.hangs(20, &plan).rect);
        wall.lower();
        wall.step(2000.0);
        assert!(!wall.shows());
        assert_eq!(wall.fly(&from, 3, &plan).rect, from.rect);
    }

    #[test]
    fn the_keys_walk_over_the_wall() {
        let plan = Plan::new(1400.0, 900.0);
        let mut wall = wall(23, 7, &plan);
        let n = plan.columns;
        // The first key lights the open message.
        assert_eq!(wall.step_from(1, 0, &plan), Some(7));
        wall.over = Some(7);
        assert_eq!(wall.step_from(1, 0, &plan), Some(8));
        assert_eq!(wall.step_from(0, 1, &plan), Some(7 + n));
        assert_eq!(wall.step_from(0, 90, &plan), Some(22));
        wall.over = Some(0);
        assert_eq!(wall.step_from(0, -1, &plan), Some(0));
    }

    /// The arrows go from one end to the other without passing a row by, and
    /// lead nowhere at the ends.
    #[test]
    fn the_arrows_turn_over_the_whole_wall() {
        for (w, h) in SIZES {
            let plan = Plan::new(w, h);
            let mut wall = wall(500, 0, &plan);
            // In a very low window it comes up with the first one centered.
            wall.scroll_to(0.0, &plan);
            assert!(!wall.leads(-1, &plan) && wall.leads(1, &plan), "{w}x{h}");
            let mut turns = 0;
            while wall.leads(1, &plan) {
                let was = wall.target();
                wall.turn(1, &plan);
                let on = wall.target() - was;
                assert!(on > 0.0 && on <= f64::from(plan.row().max(h - plan.top)), "{w}x{h}: {on}");
                turns += 1;
            }
            assert_eq!(wall.target(), plan.most(500), "{w}x{h}");
            for _ in 0..turns {
                wall.turn(-1, &plan);
            }
            assert!(wall.target() == 0.0 && !wall.leads(-1, &plan), "{w}x{h}");
        }
        // With all of them in view there is nowhere to go.
        let plan = Plan::new(1400.0, 900.0);
        let wall = wall(3, 0, &plan);
        assert!(!wall.leads(-1, &plan) && !wall.leads(1, &plan));
    }

    /// What was at a place of the list and is not any more is let go.
    #[test]
    fn another_list_takes_the_tiles_away() {
        let plan = Plan::new(1400.0, 900.0);
        let mut wall = wall(10, 0, &plan);
        wall.over = Some(9);
        assert!(!wall.tell(10, Some(0), &plan, |_| None));
        assert!(wall.tell(4, Some(1), &plan, |_| None));
        assert_eq!((wall.over, wall.open), (None, 1));
    }
}
