//! The list of messages as a reel at the left of the open one: slips that
//! say who wrote what when, hung one under the other. Those scrolled past an
//! end of it are not gone: they lie there on a pile, the last on top. Where each hangs, how the sheets of the stack become them, and how
//! the one picked unfolds into the message in the middle. No drawing here.
//!
//! What is on the list the wall knows (`wall`), which it shares that with.

use std::collections::HashMap;
use std::ops::Range;

use super::camera::{smooth, Layout, Pose, Rect};
use super::scene::{ease, hump, spring, toward, Key, Placed};
use super::sway::Swing;

/// The way up and the way down, in milliseconds.
const OPEN_MS: f32 = 1050.0;
const CLOSE_MS: f32 = 760.0;
/// How long a slip takes to light up, and to go out again.
const LIGHT_MS: f32 = 150.0;
const FADE_MS: f32 = 320.0;
/// How stiff the scrolling is, the closing of a gap in the list, and the way
/// of a message from its slip to the middle and back.
const PULL: f32 = 16.0;
const CLOSE_UP: f32 = 9.0;
const UNFOLD: f32 = 15.0;
/// The most of a way that is seen to be scrolled, and how far round the list
/// the slips are known, in heights of it.
const FARTHEST: f32 = 0.8;
pub(super) const BEYOND: f32 = 1.0;
/// The part of the way up the last slip waits.
const LATEST: f32 = 0.38;
/// How high a slip is, and what lies between two.
pub(super) const HIGH: f32 = 84.0;
const GAP: f32 = 17.0;
/// What is free above and below it all.
const FREE: f32 = 12.0;
/// How much of a pile looks out from behind its top slip once many lie there,
/// how soon it is nearly that, in slips, and how many are drawn.
const PILE: f32 = 44.0;
const SOON: f32 = 3.2;
pub(super) const PILED: f32 = 8.0;
/// How far off from the pile a slip begins to slow down, in slips, and how
/// far each lies behind the one on it.
const LANDS: f32 = 0.30;
const BEHIND: f32 = 21.0;
/// How stiff the springs are a pile spreads on, and how much it does, for the
/// scrolling and for the pointer.
const SPREADS: (f32, f32) = (150.0, 9.0);
const SPREAD: f32 = 0.55;
/// How far the list is turned to the one who reads it.
const TURNED: f32 = 0.17;

/// How many slips to either side feel the pointer, how far the nearest of
/// them make way for it, and how stiff the spring is of the one it is on.
const FEELS: usize = 4;
const PARTS: f32 = 7.0;
const STIFF: f32 = 210.0;

/// How the slips hang in a window.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Column {
    pub(super) list: Rect,
    /// It hangs beside the open message and not in its place.
    pub(super) split: bool,
    /// Where the lines of depth meet.
    vanish: (f32, f32),
}

impl Column {
    pub(super) fn new(layout: &Layout) -> Self {
        Self { list: layout.list, split: layout.split, vanish: layout.vanish }
    }

    fn row(&self) -> f32 {
        HIGH + GAP
    }

    /// How far the list can be scrolled: until the last slip lies at its foot
    /// and nothing under it.
    pub(super) fn most(&self, total: usize) -> f64 {
        let all = total as f64 * f64::from(self.row()) - f64::from(GAP);
        let room = f64::from(self.list.h - 2.0 * FREE);
        if all <= room {
            return 0.0;
        }
        // The pile over it takes some of the room, which itself goes by how
        // far it is scrolled.
        (0..4).fold(0.0, |most, _| all - room + f64::from(peek((most / f64::from(self.row())) as f32)))
    }

    /// The top of a slip, and how many slips past the ends of the list it is:
    /// below 0 on the upper pile, over 0 on the lower one.
    fn place(&self, index: f64, scroll: f64, total: usize) -> (f32, f32) {
        let row = f64::from(self.row());
        // How many lie on the upper pile, and how many on the lower.
        let above = (scroll / row).max(0.0);
        let first = f64::from(self.list.y + FREE + peek(above as f32));
        let foot = f64::from(self.list.y + self.list.h - FREE - HIGH);
        let below = ((first - foot) / row + (total as f64 - 1.0) - above).max(0.0);
        let last = foot - f64::from(peek(below as f32));
        let y = first + (index - above) * row;
        let (up, down) = ((index - above) as f32, ((last - y) / row) as f32);
        // With nothing on a pile yet there is nothing to come to lie on.
        let soft = |many: f64| LANDS.min(many as f32);
        if above > 0.0 && up < LANDS {
            ((first + row * f64::from(landing(up, soft(above)))) as f32, up.min(0.0))
        } else if below > 0.0 && down < LANDS {
            ((last - row * f64::from(landing(down, soft(below)))) as f32, (-down).max(0.0))
        } else {
            (y as f32, 0.0)
        }
    }

    fn centered(&self, index: usize, total: usize) -> f64 {
        let row = f64::from(self.row());
        let to = index as f64 * row + f64::from(HIGH / 2.0 + FREE - self.list.h / 2.0);
        // Again with the pile there is then.
        let to = to + f64::from(peek((to.max(0.0) / row) as f32));
        to.clamp(0.0, self.most(total))
    }

    /// The slips in view, those on the piles too, and those `beyond` so many
    /// heights of the list.
    pub(super) fn visible(&self, scroll: f64, total: usize, beyond: f32) -> Range<usize> {
        let row = f64::from(self.row());
        let more = f64::from(PILED) + f64::from(beyond * self.list.h) / row;
        let from = (scroll / row - more).floor().max(0.0) as usize;
        let to = ((scroll + f64::from(self.list.h)) / row + more).ceil().max(0.0) as usize;
        from.min(total)..to.min(total)
    }

    /// The slip whose place that is: turned to the reader, or on a pile,
    /// which `spread`s so much. No two lie quite alike there.
    fn hang(&self, (y, past): (f32, f32), spread: f32, chance: (f32, f32)) -> Placed {
        let (deep, up) = (past.abs(), past.signum());
        let on = smooth(0.0, 1.0, deep);
        let z = -BEHIND * deep.min(PILED);
        let out = peek(deep) * (1.0 + SPREAD * spread * smooth(0.0, 3.0, deep));
        // Of a slip that looks smaller, the edge that looks out is the one
        // that counts.
        let size = Layout::scale_at(z);
        let middle = y + HIGH / 2.0 + up * (out + (1.0 - size) * HIGH / 2.0);
        // Farther off it would show nearer to the middle of the window: it
        // stays in line with the others.
        let (across, down) = self.vanish;
        let from = |to: f32, seen: f32| to + (seen - to) / size;
        let side = self.list.x + (1.0 - size) * self.list.w / 2.0 + 4.0 * on * chance.0;
        let rect = Rect::new(from(across, side), from(down, middle) - HIGH / 2.0, self.list.w, HIGH);
        let pose = Pose {
            z,
            tilt: up * 0.05 * on,
            turn: if self.split { TURNED } else { 0.0 },
            roll: 0.011 * on * chance.1,
            alpha: 1.0 - smooth(PILED - 1.5, PILED, deep),
            fog: 0.34 * (1.0 - (-0.30 * deep).exp()),
            ..Pose::default()
        };
        Placed { rect, pose, paper: 1.0 }
    }
}

/// How far the slip so deep in a pile looks out from under the top one. There
/// is more to see of the first few, and the pile stops growing by and by.
fn peek(deep: f32) -> f32 {
    let deep = deep.max(0.0);
    PILE * (1.0 - (-deep * deep / (deep + 0.35) / SOON).exp())
}

/// A slip on its way onto a pile, both in slips from there on, comes to lie
/// softly.
fn landing(off: f32, soft: f32) -> f32 {
    if off >= soft {
        off
    } else if off <= -soft {
        0.0
    } else {
        (off + soft).powi(2) / (4.0 * soft)
    }
}

/// How a message's slip lies on a pile, from -1 to 1 aside and round.
fn chance((account, uid): Key) -> (f32, f32) {
    let mixed = (uid ^ account.rotate_left(16)).wrapping_mul(0x9E37_79B9);
    let part = |bits: u32| (bits & 0xFF) as f32 / 127.5 - 1.0;
    (part(mixed >> 24), part(mixed >> 13))
}

/// `a` turning into `b`.
pub(super) fn between(a: &Placed, b: &Placed, t: f32) -> Placed {
    let l = |x: f32, y: f32| x + (y - x) * t;
    let (p, q) = (&a.pose, &b.pose);
    Placed {
        rect: a.rect.lerp(&b.rect, t),
        pose: Pose {
            z: l(p.z, q.z),
            dy: 0.0,
            tilt: l(p.tilt, q.tilt),
            turn: l(p.turn, q.turn),
            roll: l(p.roll, q.roll),
            bend: l(p.bend, q.bend),
            alpha: l(p.alpha, q.alpha),
            fog: l(p.fog, q.fog),
            blur: l(p.blur, q.blur),
        },
        paper: l(a.paper, b.paper),
    }
}

/// A message on its way out of its slip or back into that: 0 there, 1 in the
/// middle of the window.
#[derive(Clone, Copy, Debug)]
struct Out {
    key: Key,
    at: f32,
    speed: f32,
    /// Where on the list it is, unless it is off that.
    index: Option<usize>,
}

/// A message out of its slip, as far as it is.
#[derive(Clone, Copy, Debug)]
pub(super) struct Unfolded {
    pub(super) key: Key,
    pub(super) out: f32,
    pub(super) index: Option<usize>,
}

/// How a slip gives to the pointer, each way on a spring of its own.
#[derive(Clone, Copy, Debug, Default)]
struct Feel {
    /// How far it has come up, how far it makes way, and how it tips, up and
    /// down and across.
    is: [Swing; 4],
    to: [f32; 4],
    /// How many slips from the pointer it was last.
    far: f32,
}

impl Feel {
    /// With the pointer `far` slips above it, or below, and on the slip that
    /// is `on` at `touch`.
    fn goal(far: f32, on: bool, touch: (f32, f32)) -> [f32; 4] {
        let away = far.abs();
        if on {
            return [1.0 - 0.10 * touch.1.abs(), 0.0, touch.1, touch.0];
        }
        let past = (away - 0.5).max(0.0);
        let (up, aside) = (0.30 * (-1.3 * past).exp(), PARTS * smooth(0.3, 1.0, away) * (-0.7 * past).exp());
        // The edge toward the pointer comes along with it.
        [up, far.signum() * aside, 0.5 * far.signum() * up, 0.0]
    }

    /// Those farther off are slower, so that it runs through the list.
    fn step(&mut self, secs: f32) -> bool {
        let stiff = STIFF / (1.0 + 0.45 * self.far);
        let calm = 1.05 * stiff.sqrt();
        let mut moved = false;
        for (is, to) in self.is.iter_mut().zip(self.to) {
            moved |= is.step_by((stiff, calm), to, secs, false);
        }
        moved
    }
}

#[derive(Default)]
pub(super) struct Reel {
    /// Whether it is up or on its way there, and how far of it.
    up: bool,
    at: f32,
    /// The open message, and where on the list that is.
    front: Option<Key>,
    open: usize,
    total: usize,
    pub(super) scroll: f64,
    speed: f32,
    target: f64,
    /// The slip under the pointer or the keyboard, and how brightly each one
    /// is lit that is.
    pub(super) over: Option<usize>,
    lit: HashMap<Key, f32>,
    /// Where on that slip the pointer is, from -1 to 1 each way and down, and
    /// how those round it give to that.
    pub(super) touch: (f32, f32),
    feels: HashMap<Key, Feel>,
    /// The pile the pointer is on, -1 the upper and 1 the lower, and how far
    /// the two spread.
    pub(super) pile: i32,
    spread: [Swing; 2],
    /// How far slips still are from where they belong since the list
    /// changed, and how fast they get there.
    off: HashMap<Key, (f32, f32)>,
    outs: Vec<Out>,
}

impl Reel {
    pub(super) fn is_up(&self) -> bool {
        self.up
    }

    /// Whether any of it shows.
    pub(super) fn shows(&self) -> bool {
        self.up || self.at > 0.0
    }

    /// How far the window has made room for it, 0 to 1.
    pub(super) fn shown(&self) -> f32 {
        ease(self.at)
    }

    pub(super) fn flying(&self) -> bool {
        self.at != f32::from(u8::from(self.up))
    }

    pub(super) fn raise(&mut self, front: Option<Key>, open: usize, total: usize, column: &Column) {
        self.up = true;
        (self.open, self.total) = (open, total);
        if self.at == 0.0 {
            self.front = front;
            self.outs = front.map(|key| Out { key, at: 1.0, speed: 0.0, index: Some(open) }).into_iter().collect();
            self.off.clear();
            self.jump_to(open, column);
        }
    }

    pub(super) fn lower(&mut self) {
        self.up = false;
        self.over = None;
        self.pile = 0;
    }

    /// Everything where it is going, at once.
    pub(super) fn finish(&mut self, column: &Column) {
        self.at = f32::from(u8::from(self.up));
        (self.scroll, self.speed) = (self.target, 0.0);
        self.off.clear();
        self.spread = [Swing::default(); 2];
        for feel in self.feels.values_mut() {
            feel.is = feel.to.map(|at| Swing { at, speed: 0.0 });
        }
        for i in 0..self.outs.len() {
            let to = self.goal(self.outs[i].key, column);
            (self.outs[i].at, self.outs[i].speed) = (to, 0.0);
        }
        self.outs.retain(|o| o.at > 0.0);
    }

    /// Where a message out of its slip is going.
    fn goal(&self, key: Key, column: &Column) -> f32 {
        f32::from(u8::from(self.front == Some(key) && (column.split || !self.up)))
    }

    /// Another message is open: it comes out of its slip, and the one before
    /// goes back into its own.
    /// `open` is where on the list that one is.
    pub(super) fn turn_to(&mut self, front: Option<Key>, open: usize) {
        if std::mem::replace(&mut self.front, front) == front {
            return;
        }
        self.open = open;
        if let Some(key) = front.filter(|k| self.outs.iter().all(|o| o.key != *k)) {
            let at = if self.shows() { 0.0 } else { 1.0 };
            self.outs.push(Out { key, at, speed: 0.0, index: Some(open) });
        }
    }

    /// The list as it is now. `was` says where the slips were that are known,
    /// `now` where one is by now.
    pub(super) fn tell(&mut self, total: usize, open: usize, was: &[(Key, usize)], now: impl Fn(Key) -> Option<usize>, column: &Column) {
        let row = f64::from(column.row());
        // The first that is told of it, or another folder or view altogether.
        let new = self.total == 0 || !was.is_empty() && was.iter().all(|(k, _)| now(*k).is_none());
        // Scrolled down the list stays where it is when something is put in
        // above what one looks at.
        let middle = self.scroll + f64::from(column.list.h) / 2.0;
        let near = was.iter().filter_map(|(k, i)| Some((*i, now(*k)?)));
        let pushed = near.min_by_key(|(i, _)| (*i as f64 * row - middle).abs() as u64).map_or(0.0, |(i, to)| (to as f64 - i as f64) * row);
        let pushed = if self.scroll > 1.0 { pushed.max(0.0) } else { 0.0 };
        for (key, i) in was {
            let Some(to) = now(*key) else { continue };
            let left = ((*i as f64 - to as f64) * row + pushed) as f32;
            if left != 0.0 {
                self.off.entry(*key).or_default().0 += left;
            }
        }
        (self.total, self.open) = (total, open);
        self.scroll += pushed;
        self.scroll_to(self.target + pushed, column);
        self.over = self.over.filter(|i| *i < total);
        for out in &mut self.outs {
            let known = now(out.key);
            // Off the list, or only out of what is known of it.
            let left = was.iter().any(|(k, _)| *k == out.key) && known.is_none();
            out.index = if left { None } else { known.or(out.index) };
        }
        if new && total > 0 {
            self.jump_to(open, column);
        }
    }

    // ---- Scrolling ----

    pub(super) fn target(&self) -> f64 {
        self.target
    }

    /// Where the scrolling ends, or before it is up, where it will come up.
    pub(super) fn rests_at(&self, open: usize, total: usize, column: &Column) -> f64 {
        if self.shows() { self.target } else { column.centered(open, total) }
    }

    pub(super) fn scroll_to(&mut self, to: f64, column: &Column) {
        self.target = to.clamp(0.0, column.most(self.total));
        // Of a long way only the end is gone, past slips that are known.
        let far = f64::from(FARTHEST * column.list.h);
        self.scroll = self.scroll.clamp(self.target - far, self.target + far);
    }

    pub(super) fn jump_to(&mut self, index: usize, column: &Column) {
        self.scroll_to(column.centered(index, self.total), column);
        (self.scroll, self.speed) = (self.target, 0.0);
    }

    /// Scroll no farther than it takes for `index` and the one next to it to
    /// be in view and on no pile.
    pub(super) fn show(&mut self, index: usize, column: &Column) {
        let row = f64::from(column.row());
        let top = (index as f64 - 1.0) * row;
        let foot = (index as f64 + 1.0) * row + f64::from(2.0 * (FREE + PILE) + HIGH - column.list.h);
        self.scroll_to(self.target.min(top).max(foot.min(top)), column);
    }

    /// Leaf through to what lies on a pile: nearly as far as is in view.
    pub(super) fn leaf(&mut self, pile: i32, column: &Column) {
        let page = f64::from(column.list.h - 2.0 * (FREE + PILE) - column.row()).max(f64::from(column.row()));
        self.scroll_to(self.target + f64::from(pile) * page, column);
    }

    /// The slip a key leads to from the one it is on.
    pub(super) fn step_from(&self, rows: i64) -> Option<usize> {
        let last = self.total.checked_sub(1)? as i64;
        Some((self.over.unwrap_or(self.open) as i64 + rows).clamp(0, last) as usize)
    }

    // ---- Moving ----

    /// One frame of `ms`. Whether anything has another place or light now.
    pub(super) fn step(&mut self, ms: f32, column: &Column, key_of: impl Fn(usize) -> Option<Key>) -> bool {
        let secs = ms / 1000.0;
        let to = f32::from(u8::from(self.up));
        let mut changed = toward(&mut self.at, to, ms / if self.up { OPEN_MS } else { CLOSE_MS });
        if self.scroll != self.target {
            let mut left = (self.scroll - self.target) as f32;
            spring(&mut left, &mut self.speed, 0.0, PULL, secs);
            if left.abs() < 0.2 && self.speed.abs() < 4.0 {
                (left, self.speed) = (0.0, 0.0);
            }
            self.scroll = self.target + f64::from(left);
            changed = true;
        }
        for off in self.off.values_mut() {
            spring(&mut off.0, &mut off.1, 0.0, CLOSE_UP, secs);
            if off.0.abs() < 0.2 && off.1.abs() < 4.0 {
                *off = (0.0, 0.0);
            }
            changed = true;
        }
        self.off.retain(|_, off| *off != (0.0, 0.0));
        for i in 0..self.outs.len() {
            let to = self.goal(self.outs[i].key, column);
            let out = &mut self.outs[i];
            if out.at != to {
                spring(&mut out.at, &mut out.speed, to, UNFOLD, secs);
                changed = true;
            }
        }
        self.outs.retain(|o| o.at > 0.0 || self.front == Some(o.key));
        changed |= self.feel(secs, &key_of);
        let rush = (self.speed / 1500.0).clamp(-1.0, 1.0);
        for (i, spread) in self.spread.iter_mut().enumerate() {
            let way = [-1, 1][i];
            // The pile that is added to spreads, and the one pointed at.
            let to = (-rush * way as f32).max(if self.pile == way { 0.8 } else { 0.0 });
            changed |= spread.step_by(SPREADS, to, secs, false);
        }
        let over = self.over.and_then(key_of);
        if let Some(over) = over {
            self.lit.entry(over).or_insert(0.0);
        }
        for (key, lit) in &mut self.lit {
            let on = over == Some(*key);
            changed |= toward(lit, f32::from(u8::from(on)), ms / if on { LIGHT_MS } else { FADE_MS });
        }
        self.lit.retain(|key, lit| *lit > 0.0 || over == Some(*key));
        changed
    }

    /// The slips give to the pointer as grass does to a hand: the one under it
    /// comes up and tips, and those round it make way.
    fn feel(&mut self, secs: f32, key_of: &impl Fn(usize) -> Option<Key>) -> bool {
        for feel in self.feels.values_mut() {
            feel.to = [0.0; 4];
        }
        if let Some(over) = self.over {
            let at = over as f32 + 0.5 * self.touch.1;
            for i in over.saturating_sub(FEELS)..(over + FEELS + 1).min(self.total) {
                let Some(key) = key_of(i) else { continue };
                let far = i as f32 - at;
                let feel = self.feels.entry(key).or_default();
                (feel.to, feel.far) = (Feel::goal(far, i == over, self.touch), far.abs());
            }
        }
        let mut moved = false;
        for feel in self.feels.values_mut() {
            moved |= feel.step(secs);
        }
        self.feels.retain(|_, f| f.to != [0.0; 4] || f.is.iter().any(|s| s.at != 0.0 || s.speed != 0.0));
        moved
    }

    pub(super) fn moving(&self) -> bool {
        self.flying() || self.scroll != self.target || !self.off.is_empty() || self.outs.iter().any(|o| o.at != 0.0 && o.at != 1.0)
    }

    /// Whether the open message lies in the middle of the window, for the
    /// reader to come up over it.
    pub(super) fn holds_front(&self, column: &Column) -> bool {
        let there = |o: &Out| self.front == Some(o.key) && o.at > 0.998;
        !self.shows() || (!self.flying() && column.split && self.outs.iter().any(there))
    }

    pub(super) fn is_out(&self, key: Key) -> bool {
        self.shows() && self.outs.iter().any(|o| o.key == key)
    }

    /// The messages out of their slips, the one that comes last.
    pub(super) fn unfolded(&self) -> Vec<Unfolded> {
        let mut all: Vec<Unfolded> = self.outs.iter().map(|o| Unfolded { key: o.key, out: o.at.clamp(0.0, 1.0), index: o.index }).collect();
        all.sort_by_key(|u| self.front == Some(u.key));
        all
    }

    /// How far a slip has come of its way, the open message's first.
    pub(super) fn come(&self, index: usize) -> f32 {
        let wait = (index.abs_diff(self.open) as f32 * 0.045).min(LATEST);
        ease(((self.at - wait) / (1.0 - LATEST)).clamp(0.0, 1.0))
    }

    pub(super) fn is_open(&self, key: Key) -> bool {
        self.front == Some(key)
    }

    /// How much of the open message's slip `key`'s is: as far as that is out.
    pub(super) fn openness(&self, key: Key) -> f32 {
        self.outs.iter().find(|o| o.key == key).map_or(0.0, |o| o.at.clamp(0.0, 1.0)).max(f32::from(u8::from(self.is_open(key) && !self.up)))
    }

    pub(super) fn light(&self, key: Key) -> f32 {
        self.lit.get(&key).map_or(0.0, |l| smooth(0.0, 1.0, *l))
    }

    /// Where a slip hangs with no pointer near it, and how deep on a pile.
    fn hung(&self, index: usize, key: Key, column: &Column) -> (Placed, f32) {
        let off = self.off.get(&key).map_or(0.0, |o| o.0);
        let at = column.place(index as f64 + f64::from(off / column.row()), self.scroll, self.total);
        let spread = self.spread[usize::from(at.1 > 0.0)].at.clamp(-0.6, 1.3);
        (column.hang(at, spread, chance(key)), at.1.abs())
    }

    /// How deep on a pile a slip is, in slips: 0 on none.
    pub(super) fn deep(&self, index: usize, key: Key, column: &Column) -> f32 {
        self.hung(index, key, column).1
    }

    /// Where a slip hangs: nearer when the pointer is on it, and that of the
    /// open message nearest, toward that.
    pub(super) fn hangs(&self, index: usize, key: Key, column: &Column) -> Placed {
        let (mut at, deep) = self.hung(index, key, column);
        // On a pile there is no room for that, but for the open one to look
        // out a little at the side.
        let free = 1.0 - smooth(0.0, 0.8, deep);
        let feel = self.feels.get(&key).copied().unwrap_or_default();
        let [up, aside, tip, lean] = feel.is.map(|s| s.at * free);
        let shift = 9.0 * (1.0 - free) * self.openness(key);
        let open = self.openness(key) * free;
        let (near, side) = (28.0 * up * (1.0 - 0.5 * open) + 34.0 * open, 6.0 * up * (1.0 - open) + 13.0 * open);
        let flat = 1.0 - 0.55 * up.clamp(0.0, 1.0).max(open);
        at.pose.z += near;
        at.rect.y += aside;
        at.pose.tilt = at.pose.tilt * flat - 0.13 * tip;
        at.pose.turn = at.pose.turn * flat + 0.045 * lean;
        // It bows as it is moved, and hangs flat once it is there.
        at.pose.bend += (0.9 * free * feel.is[0].speed).clamp(-6.0, 6.0);
        if column.split {
            at.rect.x += side + shift;
        }
        at
    }

    /// A sheet of the stack on its way from there to its slip.
    pub(super) fn fly(&self, from: &Placed, index: usize, key: Key, column: &Column) -> Placed {
        let t = self.come(index);
        let mut at = between(from, &self.hangs(index, key, column), t);
        at.pose.z += 70.0 * hump(t);
        at.pose.turn += 0.30 * hump(t);
        at.pose.bend += 18.0 * hump(t);
        at
    }

    /// A slip that has no sheet in the stack: out of the dark at the side.
    pub(super) fn rise(&self, index: usize, key: Key, column: &Column) -> Placed {
        let mut at = self.hangs(index, key, column);
        let left = 1.0 - self.come(index);
        at.rect.x -= 150.0 * left;
        at.pose.z -= 620.0 * left;
        at.pose.turn += 0.55 * left;
        at.pose.alpha *= 1.0 - smooth(0.20, 0.90, left);
        at
    }

    /// A message between its slip and `paper` in the middle of the window.
    /// One off the list falls away instead.
    pub(super) fn unfold(&self, u: &Unfolded, paper: &Placed, column: &Column) -> Placed {
        let t = u.out;
        let Some(index) = u.index else {
            let mut at = *paper;
            let gone = 1.0 - t;
            at.rect.y += 420.0 * gone * gone;
            at.pose.z -= 420.0 * gone;
            at.pose.tilt += 0.55 * gone;
            at.pose.roll += 0.20 * gone;
            at.pose.alpha *= smooth(0.15, 0.75, t);
            return at;
        };
        let mut slip = self.hangs(index, u.key, column);
        slip.pose.alpha = slip.pose.alpha.max(smooth(0.0, 0.4, t));
        let mut at = between(&slip, paper, t);
        at.pose.z += 110.0 * hump(t);
        at.pose.turn += 0.26 * hump(t);
        at.pose.bend += 34.0 * hump(t);
        // It lies on the slip it comes out of, which looks the same.
        at.pose.alpha *= smooth(0.0, 0.10, t);
        at
    }

    /// The slip at a point of the window.
    pub(super) fn pick(&self, layout: &Layout, column: &Column, key_of: impl Fn(usize) -> Option<Key>, x: f32, y: f32) -> Option<usize> {
        if !column.list.contains(x.max(column.list.x), y) {
            return None;
        }
        column.visible(self.scroll, self.total, 0.0).find(|i| {
            key_of(*i).is_some_and(|key| {
                // Where it hung before it gave to the pointer, or it could get
                // away from that and come back without end.
                let (at, deep) = self.hung(*i, key, column);
                let mut seen = layout.project_rect(&at.rect, at.pose.z);
                // Half the gap to the next on either side is its own too.
                (seen.y, seen.h) = (seen.y - GAP / 2.0, seen.h + GAP);
                deep < 0.6 && seen.contains(x, y)
            })
        })
    }

    /// The pile at a point of the window, -1 the upper and 1 the lower, or 0.
    pub(super) fn pile_at(&self, column: &Column, x: f32, y: f32) -> i32 {
        let list = &column.list;
        if x < list.x || x > list.x + list.w {
            return 0;
        }
        let past = |index: usize| column.place(index as f64, self.scroll, self.total);
        let last = self.total.saturating_sub(1);
        let upper = peek((self.scroll / f64::from(column.row())) as f32);
        let lower = peek(past(last).1);
        if y > list.y && y < list.y + FREE + upper - GAP / 2.0 {
            -1
        } else if y < list.y + list.h && y > list.y + list.h - FREE - lower + GAP / 2.0 {
            1
        } else {
            0
        }
    }

    /// Where on that slip the point is, from -1 to 1 each way and down.
    pub(super) fn touched(&self, layout: &Layout, column: &Column, index: usize, key: Key, x: f32, y: f32) -> (f32, f32) {
        let (at, _) = self.hung(index, key, column);
        let seen = layout.project_rect(&at.rect, at.pose.z);
        let on = |at: f32, from: f32, long: f32| ((at - from) / long.max(1.0) * 2.0 - 1.0).clamp(-1.0, 1.0);
        (on(x, seen.x, seen.w), on(y, seen.y, seen.h))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(w: f32, h: f32) -> (Layout, Column) {
        let layout = Layout::new(w, h).before_list(1.0);
        (layout, Column::new(&layout))
    }

    fn key(i: usize) -> Key {
        (1, i as u32)
    }

    fn reel(total: usize, open: usize, column: &Column) -> Reel {
        let mut reel = Reel::default();
        reel.raise(Some(key(open)), open, total, column);
        reel.finish(column);
        reel
    }

    const SIZES: [(f32, f32); 5] = [(1400.0, 900.0), (2560.0, 1440.0), (1060.0, 600.0), (420.0, 800.0), (900.0, 500.0)];

    fn rest(reel: &mut Reel, column: &Column) {
        let mut frames = 0;
        while reel.step(16.0, column, |i| Some(key(i))) || reel.moving() {
            frames += 1;
            assert!(frames < 400);
        }
    }

    #[test]
    fn the_open_message_s_slip_is_in_view_in_a_list_of_any_length() {
        for (w, h) in SIZES {
            let (layout, column) = at(w, h);
            for total in [1, 6, 40, 200_001] {
                for open in [0, total / 2, total - 1] {
                    let reel = reel(total, open, &column);
                    let slip = reel.hangs(open, key(open), &column);
                    assert!(slip.pose.alpha > 0.99, "{w}x{h} {open} of {total}: {:?}", slip.pose);
                    let seen = layout.project_rect(&slip.rect, slip.pose.z);
                    assert!(seen.y > 0.0 && seen.y + seen.h < h, "{w}x{h} {open} of {total}: {seen:?}");
                }
            }
        }
    }

    /// Bent, turned and lit as they are, no slip gets under the message or out
    /// of the window at the side.
    #[test]
    fn the_slips_stay_beside_the_message() {
        for (w, h) in SIZES {
            let (layout, column) = at(w, h);
            let mut reel = reel(300, 150, &column);
            reel.over = Some(149);
            rest(&mut reel, &column);
            for i in column.visible(reel.scroll, 300, 0.0) {
                let slip = reel.hangs(i, key(i), &column);
                let seen = layout.project_rect(&slip.rect, slip.pose.z + slip.rect.w / 2.0 * slip.pose.turn.sin().abs());
                assert!(seen.x > 0.0 && seen.x + seen.w <= w, "{w}x{h} {i}: {seen:?}");
                assert!(!column.split || seen.x + seen.w < layout.paper.x, "{w}x{h} {i}: {seen:?}");
            }
        }
    }

    /// The upper and lower ends a slip shows.
    fn ends(layout: &Layout, slip: &Placed) -> (f32, f32) {
        let r = layout.project_rect(&slip.rect, slip.pose.z);
        (r.y, r.y + r.h)
    }

    #[test]
    fn the_slips_are_evenly_spaced() {
        for (w, h) in SIZES {
            let (layout, column) = at(w, h);
            let reel = reel(300, 150, &column);
            let seen: Vec<(f32, f32)> = column
                .visible(reel.scroll, 300, 0.0)
                .map(|i| reel.hung(i, key(i), &column))
                .filter(|(_, deep)| *deep == 0.0)
                .map(|(slip, _)| ends(&layout, &slip))
                .collect();
            for two in seen.windows(2) {
                let gap = two[1].0 - two[0].1;
                assert!((gap - GAP).abs() < 9.0, "{w}x{h}: {gap}");
            }
        }
    }

    /// Those scrolled past lie one behind the other, each looking out from
    /// under the next, and the pile grows only so far.
    #[test]
    fn the_slips_collect_in_piles_at_both_ends() {
        for (w, h) in SIZES {
            let (layout, column) = at(w, h);
            let mut reel = reel(400, 0, &column);
            let place = |reel: &Reel, i: usize| ends(&layout, &reel.hung(i, key(i), &column).0);
            let high = |reel: &Reel| reel.scroll as f32 / column.row();
            assert_eq!(place(&reel, 0).0, column.list.y + FREE, "nothing over the first");
            let mut was = 0.0;
            for many in [1_usize, 2, 4, 8, 40, 200] {
                reel.scroll_to(many as f64 * f64::from(column.row()), &column);
                reel.finish(&column);
                assert!((high(&reel) - many as f32).abs() < 1e-3);
                let top = many.min(PILED as usize - 2);
                for i in many - top..many {
                    let (upper, lower) = (place(&reel, i).0, place(&reel, i + 1).0);
                    assert!(upper < lower - 0.5 && lower - upper < 18.0, "{w}x{h} {i} of {many}: {upper} {lower}");
                }
                let grown = place(&reel, many).0 - column.list.y - FREE;
                // The uppermost lies a little lower until the next comes.
                assert!(grown > was && grown <= PILE + 0.1 * column.row(), "{w}x{h}: {grown}");
                was = grown - 1e-3;
            }
            let last = column.visible(reel.scroll, 400, 0.0).end - 1;
            let foot = column.list.y + column.list.h;
            for i in last - 5..=last {
                let at = place(&reel, i).1;
                assert!(at <= foot, "{w}x{h} {i}: {at}");
            }
            // At the very end nothing is left under the last.
            reel.scroll_to(f64::INFINITY, &column);
            reel.finish(&column);
            assert!((place(&reel, 399).1 - (foot - FREE)).abs() < 1.0, "{w}x{h}");
            assert_eq!(reel.pile_at(&column, column.list.x + 9.0, foot - FREE - 2.0), 0);
            assert_eq!(reel.pile_at(&column, column.list.x + 9.0, column.list.y + FREE + 4.0), -1);
        }
    }

    /// However slowly it is scrolled, no slip jumps.
    #[test]
    fn a_slip_comes_to_lie_softly() {
        let (_, column) = at(1400.0, 900.0);
        for total in [9, 40] {
            let mut was: Option<Vec<f32>> = None;
            let mut scroll = 0.0;
            while scroll < column.most(total) {
                let now: Vec<f32> = (0..total).map(|i| column.hang(column.place(i as f64, scroll, total), 0.0, (0.0, 0.0)).rect.y).collect();
                if let Some(was) = was {
                    assert!(was.iter().zip(&now).all(|(a, b)| (a - b).abs() < 3.2 && *b <= a + 0.6), "{total} at {scroll}");
                }
                was = Some(now);
                scroll += 2.0;
            }
        }
    }

    /// The slip under the pointer comes up past where it stays, those beside
    /// it make way, and all are back once it has gone.
    #[test]
    fn the_slips_give_to_the_pointer() {
        let (_, column) = at(1400.0, 900.0);
        let mut reel = reel(300, 150, &column);
        let was = |i: usize, reel: &Reel| reel.hangs(i, key(i), &column);
        let before: Vec<Placed> = (145..156).map(|i| was(i, &reel)).collect();
        (reel.over, reel.touch) = (Some(148), (0.5, 0.0));
        let mut most = 0.0_f32;
        for _ in 0..200 {
            reel.step(16.0, &column, |i| Some(key(i)));
            most = most.max(was(148, &reel).pose.z);
        }
        assert!(!reel.step(16.0, &column, |i| Some(key(i))), "it comes to rest");
        let there = was(148, &reel);
        assert!(most > there.pose.z + 1.0 && there.pose.z > before[3].pose.z + 20.0);
        assert!(was(147, &reel).rect.y < before[2].rect.y - 3.0 && was(149, &reel).rect.y > before[4].rect.y + 3.0);
        reel.over = None;
        rest(&mut reel, &column);
        assert!((145..156).all(|i| was(i, &reel).rect == before[i - 145].rect));
        assert!(reel.feels.is_empty());
    }

    /// Those out of the range drawn cannot be seen.
    #[test]
    fn a_slip_is_gone_before_it_is_left_out() {
        for (w, h) in SIZES {
            let (_, column) = at(w, h);
            for scroll in [0.0, 333.0, 1000.0, 5555.0] {
                let seen = column.visible(scroll, 400, 0.0);
                for i in (0..400).filter(|i| !seen.contains(i)) {
                    assert!(column.hang(column.place(i as f64, scroll, 400), 0.0, (0.0, 0.0)).pose.alpha < 0.01, "{w}x{h} {i}");
                }
                assert!(seen.len() < 60);
            }
        }
    }

    #[test]
    fn a_long_way_is_not_scrolled_past_the_unknown() {
        for (w, h) in SIZES {
            let (_, column) = at(w, h);
            let mut reel = reel(200_000, 0, &column);
            reel.scroll_to(f64::INFINITY, &column);
            let known = column.visible(reel.target(), 200_000, BEYOND);
            while reel.moving() {
                let seen = column.visible(reel.scroll, 200_000, 0.0);
                assert!(known.start <= seen.start && seen.end <= known.end, "{w}x{h}");
                reel.step(16.0, &column, |i| Some(key(i)));
            }
        }
    }

    /// The message picked comes out of its slip and the other goes back.
    #[test]
    fn one_message_takes_the_other_s_place() {
        let (_, column) = at(1400.0, 900.0);
        let mut reel = reel(30, 2, &column);
        assert!(reel.holds_front(&column));
        reel.turn_to(Some(key(4)), 4);
        reel.tell(30, 4, &[], |k| Some(k.1 as usize), &column);
        assert!(!reel.holds_front(&column) && reel.unfolded().len() == 2);
        let paper = Placed { rect: Rect::new(400.0, 46.0, 700.0, 800.0), pose: Pose { alpha: 1.0, ..Pose::default() }, paper: 1.0 };
        let first = reel.unfolded()[0];
        assert_eq!((first.key, reel.unfold(&first, &paper, &column).rect), (key(2), paper.rect));
        rest(&mut reel, &column);
        assert!(reel.holds_front(&column));
        let left = reel.unfolded();
        assert_eq!((left.len(), left[0].key, left[0].out), (1, key(4), 1.0));
        assert_eq!(reel.unfold(&left[0], &paper, &column).rect, paper.rect);
    }

    /// With no room beside it the message goes back into its slip, and comes
    /// out again as the list goes.
    #[test]
    fn in_a_narrow_window_the_list_takes_the_message_s_place() {
        let (_, column) = at(700.0, 900.0);
        let mut reel = Reel::default();
        reel.raise(Some(key(3)), 3, 30, &column);
        rest(&mut reel, &column);
        assert!(!reel.holds_front(&column));
        assert!(reel.unfolded().iter().all(|u| u.out == 0.0));
        reel.lower();
        rest(&mut reel, &column);
        assert!(!reel.shows() && reel.holds_front(&column) && reel.unfolded()[0].out == 1.0);
    }

    /// A message gone from the list leaves a gap that closes, and one that
    /// comes in above does not move what is looked at.
    #[test]
    fn the_list_closes_up_and_stands_still() {
        let (_, column) = at(1400.0, 900.0);
        let mut reel = reel(100, 1, &column);
        let was: Vec<(Key, usize)> = (0..10).map(|i| (key(i), i)).collect();
        let before = reel.hangs(5, key(5), &column).rect.y;
        let now = |k: Key| (k.1 != 1).then_some(k.1 as usize - usize::from(k.1 > 1));
        reel.turn_to(Some(key(2)), 1);
        reel.tell(99, 1, &was, now, &column);
        assert!((reel.hangs(4, key(5), &column).rect.y - before).abs() < 0.01);
        assert_eq!(reel.unfolded()[0].index, None);
        rest(&mut reel, &column);
        assert!(reel.hangs(4, key(5), &column).rect.y < before - 80.0);

        let mut reel = self::reel(100, 50, &column);
        let was: Vec<(Key, usize)> = (40..60).map(|i| (key(i), i)).collect();
        let before = reel.hangs(50, key(50), &column).rect.y;
        reel.tell(102, 52, &was, |k| Some(k.1 as usize + 2), &column);
        assert!((reel.hangs(52, key(50), &column).rect.y - before).abs() < 0.01);
        assert!(!reel.moving());
        // Of another list altogether the open one is looked at.
        reel.tell(200, 150, &was, |_| None, &column);
        assert_eq!(reel.scroll, column.centered(150, 200));
    }

    #[test]
    fn the_pointer_finds_the_slip_it_is_on() {
        for (w, h) in SIZES {
            let (layout, column) = at(w, h);
            let mut reel = reel(500, 250, &column);
            for i in column.visible(reel.scroll, 500, 0.0) {
                let slip = reel.hangs(i, key(i), &column);
                let r = layout.project_rect(&slip.rect, slip.pose.z);
                let (x, y) = (r.x + r.w / 2.0, r.y + r.h / 2.0);
                if reel.deep(i, key(i), &column) == 0.0 && y > column.list.y && y < column.list.y + column.list.h {
                    let pick = |reel: &Reel| reel.pick(&layout, &column, |i| Some(key(i)), x, y);
                    assert_eq!(pick(&reel), Some(i), "{w}x{h}");
                    // Lit, it does not move out from under the pointer.
                    reel.over = Some(i);
                    (0..30).for_each(|_| _ = reel.step(16.0, &column, |i| Some(key(i))));
                    assert_eq!(pick(&reel), Some(i), "{w}x{h}");
                    reel.over = None;
                }
            }
            assert_eq!(reel.pick(&layout, &column, |i| Some(key(i)), w - 1.0, 1.0), None);
        }
    }

    #[test]
    fn it_comes_from_the_stack_and_goes_back_there() {
        let (_, column) = at(1400.0, 900.0);
        let mut reel = Reel::default();
        reel.raise(Some(key(3)), 3, 100, &column);
        let from = Placed { rect: Rect::new(270.0, 189.0, 860.0, 653.0), pose: Pose { alpha: 1.0, ..Pose::default() }, paper: 1.0 };
        assert_eq!(reel.fly(&from, 4, key(4), &column).rect, from.rect);
        assert_eq!(reel.rise(5, key(5), &column).pose.alpha, 0.0);
        rest(&mut reel, &column);
        assert_eq!(reel.fly(&from, 4, key(4), &column).rect, reel.hangs(4, key(4), &column).rect);
        reel.lower();
        rest(&mut reel, &column);
        assert!(!reel.shows());
        assert_eq!(reel.fly(&from, 4, key(4), &column).rect, from.rect);
    }
}
