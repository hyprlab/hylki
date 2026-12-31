//! Where everything stands in Holo Mode: the room's perspective,
//! the paper's place in the window, and which sheet a point is on.
//!
//! The room is measured in the window's own pixels: x to the right, y down,
//! z toward the reader. The plane z = 0 lands on the window one to one, so
//! a sheet at rest there lines up with the widgets laid over it exactly.

/// How far the eye is from the plane z = 0, in pixels.
pub(super) const EYE: f32 = 1500.0;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(super) struct Rect {
    pub(super) x: f32,
    pub(super) y: f32,
    pub(super) w: f32,
    pub(super) h: f32,
}

impl Rect {
    pub(super) fn new(x: f32, y: f32, w: f32, h: f32) -> Self {
        Self { x, y, w, h }
    }

    pub(super) fn lerp(&self, to: &Rect, t: f32) -> Rect {
        let l = |a: f32, b: f32| a + (b - a) * t;
        Rect::new(l(self.x, to.x), l(self.y, to.y), l(self.w, to.w), l(self.h, to.h))
    }

    pub(super) fn contains(&self, x: f32, y: f32) -> bool {
        x >= self.x && x < self.x + self.w && y >= self.y && y < self.y + self.h
    }

    /// The part of this inside `other`, if any of it is.
    pub(super) fn clip(&self, other: &Rect) -> Option<Rect> {
        let (x, y) = (self.x.max(other.x), self.y.max(other.y));
        let r = (self.x + self.w).min(other.x + other.w);
        let b = (self.y + self.h).min(other.y + other.h);
        (r > x && b > y).then(|| Rect::new(x, y, r - x, b - y))
    }
}

/// The blank strip along the top of the paper, over the live message.
pub(super) const PAPER_EDGE: f32 = 18.0;
/// How round a sheet's corners are. The strip is tall enough to clear them.
pub(super) const RADIUS: f32 = 18.0;

/// A sheet without its strip.
pub(super) fn under_edge(paper: &Rect) -> Rect {
    Rect::new(paper.x, paper.y + PAPER_EDGE, paper.w, paper.h - PAPER_EDGE)
}

/// From this width on the controls stand beside the message.
const WIDE: f32 = 860.0;

/// From this width on, what is being written lies beside the message it
/// answers; in a narrower window it lies in front of it.
const SIDE_BY_SIDE: f32 = 1120.0;

/// How much of the window's foot the Exit button takes, with the room round
/// it, and the room between the controls.
const EXIT: f32 = 44.0;
const CLOSE: f32 = 8.0;
/// How far the controls keep from the handle at the window's edge, and from a
/// drawer and the message when they are between those.
const HANDLE: f32 = 36.0;
pub(super) const TIGHT: f32 = 8.0;
/// The smallest of the three side by side, pushed aside as they may be.
const SMALLEST: f32 = 40.0;

/// From this width on the list of messages has room beside the open one. In a
/// narrower window it takes that one's place.
const WITH_LIST: f32 = 1060.0;
/// What lies between the list and the window's edge, with the handle there,
/// and between the list and the message.
const BESIDE_HANDLE: f32 = 46.0;
const BESIDE_LIST: f32 = 42.0;
/// From which widths on a list of cards has three and four of them abreast,
/// and how wide one in the sheet's place is for three.
const WITH_THREE: f32 = 1240.0;
const WITH_FOUR: f32 = 2400.0;
const THREE_IN: f32 = 480.0;

/// The least that is left of the front sheet beside a pane of its view's: with
/// less room than that the pane lies over it.
const WITH_PANE: f32 = 620.0;
const BESIDE_PANE: f32 = 26.0;

/// How wide the front sheet gets for a message: more would make lines too
/// long to read.
pub(crate) const MAIL_WIDE: f32 = 860.0;

/// The window laid out for the mode.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Layout {
    pub(super) width: f32,
    pub(super) height: f32,
    /// How wide the front sheet gets.
    pub(super) most: f32,
    /// Where the lines of depth meet.
    pub(super) vanish: (f32, f32),
    /// The front sheet.
    pub(super) paper: Rect,
    /// The sheet being written on, when there is one.
    pub(super) desk: Rect,
    /// How far the whole stack stands back for that sheet, in sheets.
    pub(super) back: f32,
    /// The two arrows: deeper into the stack, and back out of it.
    pub(super) deeper: Rect,
    pub(super) nearer: Rect,
    /// Under them side by side what says how the messages stand: the slabs
    /// for the list, those for the stack, and the cubes for the wall of all.
    pub(super) slabs: Rect,
    pub(super) sheaf: Rect,
    pub(super) cubes: Rect,
    /// The switch under those between light and dark sheets.
    pub(super) lamp: Rect,
    /// The waves under that, which leave only the scene.
    pub(super) waves: Rect,
    /// Where the list hangs when it is up, and whether that is beside the
    /// front sheet and not in its place.
    pub(super) list: Rect,
    pub(super) split: bool,
    /// How many hang side by side in it: one is a slip, more are cards.
    pub(super) across: usize,
    /// How far the slabs for the stack have gone from between the other two,
    /// for a view that has none to go back to.
    pub(super) pair: f32,
}

/// The arrows, the three that say how the messages stand (in a list, in the
/// stack or on the wall), the switch and the waves, at the right of `paper` or
/// in a row under it. The stack's have no size left with `pair` at 1.
fn controls(width: f32, height: f32, paper: &Rect, wide: bool, pair: f32) -> [Rect; 7] {
    if !wide {
        let many = 7.0 - pair;
        let side = ((width - 24.0 - (many - 1.0) * CLOSE) / many).min(76.0);
        let y = height - EXIT - side;
        let x = width / 2.0 - many / 2.0 * side - (many - 1.0) / 2.0 * CLOSE;
        let of = |i: f32| Rect::new(x + i * (side + CLOSE), y, side, side);
        let sheaf = shrunk(of(3.0 - pair / 2.0), pair);
        return [of(0.0), of(1.0), of(2.0), sheaf, of(4.0 - pair), of(5.0 - pair), of(6.0 - pair)];
    }
    // One above the other, smaller in a low window.
    let clear = height - 24.0;
    let side = ((clear - 4.0 * CLOSE) / 5.0).clamp(40.0, 96.0);
    let all = 5.0 * side + 4.0 * CLOSE;
    // Halfway between the message and the window's edge, and clear of the
    // handle there.
    let (from, room) = (paper.x + paper.w, width - paper.x - paper.w);
    // Two are as large as three would be.
    let small = side.min(((room - 2.0 * HANDLE) / 3.0).max(SMALLEST.min((room - HANDLE - CLOSE) / 3.0))).floor();
    let many = 3.0 - pair;
    let middle = (from + room / 2.0).min(width - HANDLE - many / 2.0 * small);
    let y = (paper.y + paper.h * 0.5 - all / 2.0).min(height - 12.0 - all).max(12.0);
    let row = |i: f32| y + i * (side + CLOSE);
    let one = |i: f32| Rect::new(middle - side / 2.0, row(i), side, side);
    // Side by side, the stack in the middle. Their pictures leave room enough
    // between them.
    let left = (middle - many / 2.0 * small).round();
    let of = |i: f32| Rect::new(left + i * small, row(2.0) + (side - small) / 2.0, small, small);
    let sheaf = shrunk(of(1.0 - pair / 2.0), pair);
    [one(0.0), one(1.0), of(0.0), sheaf, of(2.0 - pair), one(3.0), one(4.0)]
}

/// `r` with so much of its size gone, around its middle.
fn shrunk(r: Rect, gone: f32) -> Rect {
    let (w, h) = (r.w * (1.0 - gone), r.h * (1.0 - gone));
    Rect::new(r.x + (r.w - w) / 2.0, r.y + (r.h - h) / 2.0, w, h)
}

impl Layout {
    #[cfg(test)]
    pub(super) fn new(width: f32, height: f32) -> Self {
        Self::cut(width, height, MAIL_WIDE)
    }

    /// With sheets of at most this width.
    pub(super) fn cut(width: f32, height: f32, most: f32) -> Self {
        let wide = width >= WIDE;
        // The stack rises above the front sheet and needs the room there.
        let top = (height * 0.21).clamp(76.0, 210.0);
        let bottom = if wide { 58.0 } else { EXIT + 88.0 };
        let side = if wide { (width * 0.20).clamp(172.0, 250.0) } else { 16.0 };
        let paper_w = (width - 2.0 * side).clamp(1.0, most).round();
        // Whole pixels: the live message is laid out on this rectangle.
        let paper = Rect::new(
            ((width - paper_w) / 2.0).round(),
            top.round(),
            paper_w,
            (height - top.round() - bottom).max(1.0),
        );
        let [deeper, nearer, slabs, sheaf, cubes, lamp, waves] = controls(width, height, &paper, wide, 0.0);
        // Before the front sheet, over the controls where those are under it.
        let list_w = paper_w.min(620.0).round();
        let foot = if wide { height - EXIT - 24.0 } else { deeper.y - 10.0 };
        let list = Rect::new(((width - list_w) / 2.0).round(), 52.0, list_w, (foot - 52.0).max(1.0));
        Self {
            width,
            height,
            most,
            vanish: (width / 2.0, (top * 0.12).round()),
            paper,
            desk: Rect::new(paper.x, paper.y, paper.w, (height - paper.y - if wide { 24.0 } else { EXIT + 8.0 }).max(1.0)),
            back: 0.0,
            deeper,
            nearer,
            slabs,
            sheaf,
            cubes,
            lamp,
            waves,
            list,
            split: false,
            across: 1,
            pair: 0.0,
        }
    }

    /// With the slabs for the stack `t` of the way gone, and the others closer
    /// together for it.
    pub(super) fn in_pair(mut self, t: f32) -> Self {
        if t > 0.0 {
            let paper = Self::cut(self.width, self.height, self.most).paper;
            self.pair = t;
            self = self.with_controls(controls(self.width, self.height, &paper, self.beside(), t));
        }
        self
    }

    /// The window with the list of messages up: beside the open one, which has
    /// the height the stack no longer needs. With `cards` it is a wider one of
    /// some abreast.
    fn listing(width: f32, height: f32, most: f32, cards: bool) -> Self {
        let mut layout = Self::cut(width, height, most);
        if width < WITH_LIST {
            layout.across = if !cards { 1 } else if layout.list.w < THREE_IN { 2 } else { 3 };
            return layout;
        }
        let (across, least, widest) = match width {
            _ if !cards => (1, 268.0, 400.0),
            w if w < WITH_THREE => (2, 276.0, 330.0),
            w if w < WITH_FOUR => (3, 350.0, 520.0),
            _ => (4, 640.0, 760.0),
        };
        layout.across = across;
        let share = if cards { 0.27 } else { 0.235 };
        let list_w = (width * share).clamp(least, widest).round();
        let first = BESIDE_HANDLE + list_w + BESIDE_LIST;
        // The message ends at the right where it does with the stack, so that
        // the controls beside it stay where they are and a second click where
        // the first was undoes it.
        let to = layout.paper.x + layout.paper.w;
        let x = layout.paper.x.max(first).ceil();
        layout.paper = Rect::new(x, 46.0, to - x, (height - 46.0 - 30.0).max(1.0).round());
        layout.list = Rect::new(x - BESIDE_LIST - list_w, 34.0, list_w, (height - 34.0 - EXIT - 14.0).max(1.0));
        Self { split: true, ..layout }
    }

    /// With the list of messages `t` of the way up, which is looked at from
    /// its middle.
    pub(super) fn before_list(mut self, t: f32, cards: bool) -> Self {
        let to = Self::listing(self.width, self.height, self.most, cards);
        (self.list, self.split, self.across) = (to.list, to.split, to.across);
        if t > 0.0 {
            self.paper = if t >= 1.0 { to.paper } else { self.paper.lerp(&to.paper, t) };
            self.vanish.1 += (self.height / 2.0 - self.vanish.1) * t;
        }
        self
    }

    /// With a pane of the view's `t` of the way there, in the list's place: as
    /// high as the front sheet, which ends at the right where it did and keeps
    /// the stack behind it.
    pub(super) fn before_pane(mut self, t: f32) -> Self {
        let wide = (self.width * 0.22).clamp(280.0, 380.0).round();
        let to = self.paper.x + self.paper.w;
        let x = self.paper.x.max(BESIDE_HANDLE + wide + BESIDE_PANE).ceil();
        self.split = self.width >= WIDE && to - x >= WITH_PANE;
        if !self.split {
            self.list = self.paper;
            return self;
        }
        self.list = Rect::new(x - BESIDE_PANE - wide, self.paper.y, wide, self.paper.h);
        if t > 0.0 {
            let there = Rect::new(x, self.paper.y, to - x, self.paper.h);
            self.vanish.0 += (there.x + there.w / 2.0 - self.paper.x - self.paper.w / 2.0) * t;
            self.paper = if t >= 1.0 { there } else { self.paper.lerp(&there, t) };
        }
        self
    }

    /// Where the controls go for a drawer whose edge is at `edge`: between
    /// that and the message, closer together where there is less room.
    pub(super) fn squeezed(&self, edge: f32) -> [Rect; 7] {
        let from = self.paper.x + self.paper.w;
        let room = edge - from - 2.0 * TIGHT;
        let many = 3.0 - self.pair;
        let small = self.slabs.w.min(room / many).max(SMALLEST.min(self.slabs.w)).floor();
        // Without that much room they are pushed in under the message.
        let middle = ((from + edge) / 2.0).min(edge - TIGHT - many / 2.0 * small);
        let mut all = self.controls();
        for (i, r) in all.iter_mut().enumerate() {
            let side = match i {
                3 => small * (1.0 - self.pair),
                2 | 4 => small,
                _ => r.w.min(room.max(SMALLEST)),
            };
            let off = if (2..5).contains(&i) { (i as f32 - 3.0) * (1.0 - self.pair / 2.0) * small } else { 0.0 };
            *r = Rect::new((middle + off - side / 2.0).round(), r.y + (r.h - side) / 2.0, side, side);
        }
        all
    }

    /// How much of the controls is left to see there.
    pub(super) fn squeezed_in(&self, edge: f32) -> f32 {
        let room = edge - self.paper.x - self.paper.w - 2.0 * TIGHT;
        smooth(0.45, 0.95, room / ((3.0 - self.pair) * SMALLEST))
    }

    /// How wide the row of those side by side is.
    pub(super) fn row(&self) -> f32 {
        (3.0 - self.pair) * self.slabs.w
    }

    pub(super) fn with_controls(mut self, all: [Rect; 7]) -> Self {
        [self.deeper, self.nearer, self.slabs, self.sheaf, self.cubes, self.lamp, self.waves] = all;
        self
    }

    /// Whether the controls stand beside the message and not under it.
    pub(super) fn beside(&self) -> bool {
        self.width >= WIDE
    }

    /// The controls, in the order they are counted in.
    pub(super) fn controls(&self) -> [Rect; 7] {
        [self.deeper, self.nearer, self.slabs, self.sheaf, self.cubes, self.lamp, self.waves]
    }

    /// With the wall of all messages `t` of the way up: the controls make way
    /// for it, one arrow at either end of them, and it is looked at from its
    /// middle.
    pub(super) fn before_wall(mut self, t: f32) -> Self {
        if t > 0.0 {
            let wide = self.width >= WIDE;
            let (width, height, low) = (self.width, self.height, self.cubes.y);
            let last = 6.0 - self.pair;
            // All of them one above the other, smaller in a low window.
            let side = if wide { self.deeper.w.min((height - 24.0 - last * CLOSE) / (last + 1.0)) } else { self.cubes.w };
            let to = |i: f32| {
                let off = (i - last / 2.0) * (side + CLOSE) - side / 2.0;
                if wide {
                    Rect::new(width - side - 20.0, height / 2.0 + off, side, side)
                } else {
                    // Over the Exit button, which has the corner there.
                    Rect::new(width / 2.0 + off, low, side, side)
                }
            };
            let gone = self.pair;
            for (own, i) in [
                (&mut self.deeper, 0.0),
                (&mut self.slabs, 1.0),
                (&mut self.cubes, 3.0 - gone),
                (&mut self.lamp, 4.0 - gone),
                (&mut self.waves, 5.0 - gone),
                (&mut self.nearer, last),
            ] {
                *own = own.lerp(&to(i), t);
            }
            self.sheaf = self.sheaf.lerp(&shrunk(to(2.0 - gone / 2.0), gone), t);
            // The lower arrow has all the others to pass on its way to the
            // end: it goes round them, and nearer than they are.
            let out = (std::f32::consts::PI * t.clamp(0.0, 1.0)).sin();
            let r = &mut self.nearer;
            let grown = 0.3 * out * r.w;
            *r = Rect::new(r.x - grown / 2.0, r.y - grown / 2.0, r.w + grown, r.h + grown);
            if wide {
                r.x -= 0.9 * side * out;
            } else {
                r.y -= 0.9 * side * out;
            }
            self.vanish.1 += (self.height / 2.0 - self.vanish.1) * t;
        }
        self
    }

    /// The window with a message being written in it.
    pub(super) fn writing(width: f32, height: f32, most: f32) -> Self {
        let mut layout = Self::cut(width, height, most);
        if width < SIDE_BY_SIDE {
            layout.back = 1.0;
            return layout;
        }
        let gap = 30.0;
        let wide = ((width - 2.0 * 46.0 - gap) / 2.0).min(820.0).floor();
        let left = ((width - 2.0 * wide - gap) / 2.0).round();
        layout.paper = Rect::new(left, layout.paper.y, wide, layout.paper.h);
        // The stack stays behind its front sheet rather than leaning over
        // to the middle of the window.
        layout.vanish.0 = left + wide / 2.0;
        layout.desk = Rect::new(left + wide + gap, layout.paper.y, wide, layout.paper.h);
        layout
    }

    /// On the way from the one to the other, `t` from 0 to 1.
    pub(super) fn between(width: f32, height: f32, most: f32, t: f32) -> Self {
        let mut layout = Self::cut(width, height, most);
        if t > 0.0 {
            let to = Self::writing(width, height, most);
            layout.paper = layout.paper.lerp(&to.paper, t);
            layout.back = to.back * t;
            layout.vanish.0 += (to.vanish.0 - layout.vanish.0) * t;
            layout.desk = to.desk;
        }
        layout
    }

    /// The part of the front sheet the live message lies on.
    pub(super) fn face(&self) -> Rect {
        under_edge(&self.paper)
    }

    /// Where a point of the room lands in the window.
    pub(super) fn project(&self, x: f32, y: f32, z: f32) -> (f32, f32) {
        let s = EYE / (EYE - z).max(1.0);
        (
            self.vanish.0 + (x - self.vanish.0) * s,
            self.vanish.1 + (y - self.vanish.1) * s,
        )
    }

    /// How large something at depth `z` shows, and the depth it shows so
    /// large at.
    pub(super) fn scale_at(z: f32) -> f32 {
        EYE / (EYE - z).max(1.0)
    }

    pub(super) fn depth_of(scale: f32) -> f32 {
        EYE - EYE / scale
    }

    /// Where the top of the sheet at `slot` shows, with nothing raised.
    pub(super) fn top_at(&self, slot: f32) -> f32 {
        self.project(0.0, self.paper.y, pose_at(slot).z).1
    }

    /// The upright rectangle `r`, standing at depth `z`, as the window
    /// shows it.
    pub(super) fn project_rect(&self, r: &Rect, z: f32) -> Rect {
        let (x, y) = self.project(r.x, r.y, z);
        let (x2, y2) = self.project(r.x + r.w, r.y + r.h, z);
        Rect::new(x, y, x2 - x, y2 - y)
    }
}

/// Where a sheet stands, by its place in the stack: 0 is the front, 1 the
/// one behind it, and below 0 it has gone past the reader.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(super) struct Pose {
    pub(super) z: f32,
    pub(super) dy: f32,
    pub(super) tilt: f32,
    pub(super) turn: f32,
    pub(super) roll: f32,
    pub(super) bend: f32,
    pub(super) alpha: f32,
    /// How much of the room's darkness lies over it, and how soft it is.
    pub(super) fog: f32,
    pub(super) blur: f32,
}

/// How many sheets stand behind the front one.
pub(super) const DEEPEST: i32 = 12;

pub(super) fn pose_at(slot: f32) -> Pose {
    if slot >= 0.0 {
        let last = DEEPEST as f32;
        Pose {
            z: -170.0 * slot - 5.0 * slot * slot,
            alpha: 1.0 - smooth(last - 1.6, last, slot),
            fog: 1.0 - (-0.17 * slot).exp(),
            blur: (slot * 0.32 - 0.1).max(0.0),
            ..Pose::default()
        }
    } else {
        // Past the reader: it tips forward, bends and falls out of view.
        let t = -slot;
        Pose {
            z: 560.0 * t,
            dy: 720.0 * t * t,
            tilt: -0.85 * t,
            bend: 90.0 * (t.min(1.0) * std::f32::consts::PI).sin(),
            alpha: 1.0 - smooth(0.45, 0.95, t),
            ..Pose::default()
        }
    }
}

pub(super) fn smooth(from: f32, to: f32, x: f32) -> f32 {
    let t = ((x - from) / (to - from)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_front_sheet_lands_on_the_window_pixel_for_pixel() {
        for (w, h) in [(1400.0, 900.0), (1920.0, 1080.0), (420.0, 760.0)] {
            let l = Layout::new(w, h);
            let front = pose_at(0.0);
            assert_eq!(l.project_rect(&l.paper, front.z), l.paper);
            assert_eq!((front.alpha, front.fog, front.blur), (1.0, 0.0, 0.0));
            assert_eq!(l.paper.x.fract(), 0.0);
            assert_eq!(l.paper.y.fract(), 0.0);
        }
    }

    #[test]
    fn each_sheet_shows_above_the_one_in_front() {
        let l = Layout::new(1400.0, 900.0);
        let top = |slot: i32| l.project_rect(&l.paper, pose_at(slot as f32).z).y;
        for slot in 1..DEEPEST {
            assert!(top(slot) < top(slot - 1) - 3.0, "sheet {slot}");
            assert!(top(slot) > 0.0, "sheet {slot} is cut off");
        }
    }

    #[test]
    fn the_paper_and_the_arrows_stay_in_the_window() {
        for w in [360.0, 600.0, 859.0, 860.0, 1000.0, 1400.0, 3000.0] {
            for h in [300.0, 600.0, 1000.0, 1700.0] {
                let l = Layout::new(w, h);
                let wall = l.before_wall(1.0);
                let listed = l.before_list(1.0, false);
                for l in [l, listed] {
                    let all = l.controls();
                    for r in all.into_iter().chain([l.paper, l.list]).chain(wall.controls()) {
                        assert!(r.x >= 0.0 && r.x + r.w <= w, "{w}x{h}: {r:?}");
                        assert!(r.y >= 0.0 && r.y + r.h <= h, "{w}x{h}: {r:?}");
                    }
                    for (i, a) in all.iter().enumerate() {
                        assert!(a.w > 38.0 && a.clip(&l.paper).is_none(), "{w}x{h}: {a:?}");
                        assert!(all[i + 1..].iter().all(|b| a.clip(b).is_none()), "{w}x{h}: {a:?}");
                    }
                }
                let all = wall.controls();
                for (i, a) in all.iter().enumerate() {
                    assert!(all[i + 1..].iter().all(|b| a.clip(b).is_none()), "{w}x{h}: {a:?}");
                }
            }
        }
    }

    /// The upper arrow is over all the others there and the lower one under
    /// them, or they are at the two ends of the row.
    #[test]
    fn the_wall_has_an_arrow_at_either_end() {
        for (w, h) in [(420.0, 800.0), (859.0, 600.0), (860.0, 600.0), (1400.0, 900.0), (3440.0, 1400.0)] {
            let l = Layout::new(w, h).before_wall(1.0);
            for r in [l.slabs, l.sheaf, l.cubes, l.lamp, l.waves] {
                if l.beside() {
                    assert!(l.deeper.y + l.deeper.h < r.y && r.y + r.h < l.nearer.y, "{w}: {r:?}");
                } else {
                    assert!(l.deeper.x + l.deeper.w < r.x && r.x + r.w < l.nearer.x, "{w}: {r:?}");
                }
            }
            assert!((l.nearer.w - l.waves.w).abs() < 0.01);
        }
    }

    /// They stand in the middle beside the message, and between that and a
    /// drawer when one is out.
    #[test]
    fn the_controls_have_the_middle_of_their_room() {
        for w in [1280.0, 1500.0, 1920.0, 2560.0, 3440.0] {
            for l in [Layout::new(w, 900.0), Layout::new(w, 900.0).before_list(1.0, false)] {
                let from = l.paper.x + l.paper.w;
                let middle = |r: &Rect| r.x + r.w / 2.0;
                for r in [l.deeper, l.sheaf, l.waves] {
                    assert!((middle(&r) - (from + w) / 2.0).abs() < 1.0, "{w}: {r:?}");
                }
                let edge = w - 300.0;
                let all = l.squeezed(edge);
                assert!(all.iter().all(|r| r.x + r.w <= edge), "{w}");
                if l.squeezed_in(edge) >= 1.0 {
                    assert!(all.iter().all(|r| r.x >= from && r.w >= 38.0), "{w}: {all:?}");
                    for (i, a) in all.iter().enumerate() {
                        assert!(all[i + 1..].iter().all(|b| a.clip(b).is_none()), "{w}: {a:?}");
                    }
                }
            }
        }
        assert_eq!(Layout::new(1920.0, 1080.0).squeezed_in(1620.0), 1.0);
        assert_eq!(Layout::new(1000.0, 700.0).squeezed_in(700.0), 0.0);
    }

    #[test]
    fn a_message_being_written_has_room_beside_the_other_or_in_front() {
        for w in [420.0, 900.0, 1119.0, 1120.0, 1400.0, 3000.0] {
            let l = Layout::writing(w, 900.0, MAIL_WIDE);
            assert!(l.desk.x >= 0.0 && l.desk.x + l.desk.w <= w, "{w}");
            assert_eq!(l.paper.clip(&l.desk).is_none(), l.back == 0.0, "{w}");
            assert_eq!(l.paper.x.fract() + l.paper.w.fract() + l.desk.x.fract(), 0.0);
        }
        assert_eq!(Layout::between(1400.0, 900.0, MAIL_WIDE, 0.0), Layout::new(1400.0, 900.0));
        assert_eq!(Layout::between(1400.0, 900.0, MAIL_WIDE, 1.0).paper, Layout::writing(1400.0, 900.0, MAIL_WIDE).paper);
    }

    /// The message is as large with the list beside it as there is room for,
    /// and in the middle of a window that is wide enough.
    #[test]
    fn the_list_has_room_beside_the_message_or_takes_its_place() {
        for w in [420.0, 900.0, 1059.0, 1060.0, 1280.0, 1700.0, 1920.0, 3440.0] {
            let l = Layout::new(w, 900.0).before_list(1.0, false);
            assert_eq!(l.split, w >= WITH_LIST);
            assert_eq!(l.paper.clip(&l.list).is_none(), l.split, "{w}");
            assert!(l.list.w > 260.0 && l.paper.w > 380.0, "{w}: {:?} {:?}", l.list, l.paper);
            assert_eq!(l.paper.x.fract() + l.paper.w.fract() + l.paper.h.fract(), 0.0, "{w}");
            if w >= 1900.0 {
                assert_eq!((l.paper.x + l.paper.w / 2.0, l.paper.w), (w / 2.0, 860.0));
            }
        }
        assert_eq!(Layout::new(1400.0, 900.0).before_list(0.0, false).paper, Layout::new(1400.0, 900.0).paper);
    }

    #[test]
    fn the_same_click_brings_the_stack_back() {
        for w in [1060.0, 1280.0, 1500.0, 1920.0, 3440.0] {
            let l = Layout::new(w, 900.0);
            assert_eq!(l.controls(), l.before_list(1.0, false).controls(), "{w}");
        }
    }

    /// Or the square corners of the live message would stand out.
    const _: () = assert!(PAPER_EDGE >= RADIUS);

    #[test]
    fn a_sheet_is_gone_once_it_has_passed() {
        assert_eq!(pose_at(-1.0).alpha, 0.0);
        assert_eq!(pose_at(DEEPEST as f32).alpha, 0.0);
    }

    /// Without the stack's the others close up around the middle, and none
    /// lies on another on the way there.
    #[test]
    fn two_icons_have_the_middle_that_three_had() {
        for w in [360.0, 700.0, 860.0, 1100.0, 1400.0, 1920.0, 3440.0] {
            let three = Layout::cut(w, 900.0, 1240.0);
            assert_eq!(three.in_pair(0.0), three);
            for t in [0.4, 1.0] {
                let two = three.in_pair(t);
                let edge = w - 300.0;
                for all in [two.controls(), two.before_wall(1.0).controls(), two.squeezed(edge)] {
                    let left: Vec<Rect> = all.into_iter().filter(|r| r.w > 0.0).collect();
                    assert_eq!(left.len(), if t < 1.0 { 7 } else { 6 }, "{w}");
                    if all == two.squeezed(edge) && two.squeezed_in(edge) < 1.0 {
                        continue;
                    }
                    for (i, a) in left.iter().enumerate() {
                        assert!(a.x >= 0.0 && a.x + a.w <= w && a.y >= 0.0 && a.y + a.h <= 900.0, "{w}: {a:?}");
                        assert!(left[i + 1..].iter().all(|b| a.clip(b).is_none_or(|c| c.w < 0.01 || c.h < 0.01)), "{w}: {a:?}");
                    }
                }
            }
            let two = three.in_pair(1.0);
            assert_eq!(two.sheaf.w, 0.0);
            if two.beside() {
                let middle = |a: &Rect, b: &Rect| (a.x + b.x + b.w) / 2.0;
                assert!((middle(&two.slabs, &two.cubes) - middle(&two.lamp, &two.lamp)).abs() <= 1.0, "{w}");
            }
        }
    }

    #[test]
    fn a_pane_has_room_beside_the_sheet_or_lies_over_it() {
        for w in [500.0, 700.0, 1100.0, 1280.0, 1400.0, 1920.0, 2560.0, 3840.0] {
            let was = Layout::cut(w, 900.0, 1240.0);
            let l = was.before_pane(1.0);
            assert_eq!(l.controls(), was.controls(), "{w}");
            if l.split {
                assert!(l.list.x >= BESIDE_HANDLE && l.list.x + l.list.w + BESIDE_PANE <= l.paper.x, "{w}");
                assert!(l.paper.w >= WITH_PANE && l.paper.x + l.paper.w == was.paper.x + was.paper.w, "{w}");
                assert_eq!((l.list.y, l.list.h), (l.paper.y, l.paper.h));
            } else {
                assert_eq!((l.list, l.paper), (was.paper, was.paper), "{w}");
            }
        }
        assert!(Layout::cut(1400.0, 900.0, 1240.0).before_pane(0.0).split);
        assert_eq!(Layout::cut(1400.0, 900.0, 1240.0).before_pane(0.0).paper, Layout::cut(1400.0, 900.0, 1240.0).paper);
    }
}
