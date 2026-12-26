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

/// From this width on, what is being written lies beside the message it
/// answers; in a narrower window it lies in front of it.
const SIDE_BY_SIDE: f32 = 1120.0;

/// How much of the window's foot the Exit button takes, with the room round
/// it, and the room between the controls.
const EXIT: f32 = 44.0;
const CLOSE: f32 = 8.0;

/// From this width on the list of messages has room beside the open one. In a
/// narrower window it takes that one's place.
const WITH_LIST: f32 = 1060.0;
/// What lies between the list and the window's edge, with the handle there,
/// and between the list and the message.
const BESIDE_HANDLE: f32 = 46.0;
const BESIDE_LIST: f32 = 42.0;

/// The window laid out for the mode.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Layout {
    pub(super) width: f32,
    pub(super) height: f32,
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
    /// The cubes under them, which bring up the wall of all messages, and
    /// beside those the slabs, which bring up the list.
    pub(super) cubes: Rect,
    pub(super) slabs: Rect,
    /// The switch under those between light and dark sheets.
    pub(super) lamp: Rect,
    /// The waves under that, which leave only the scene.
    pub(super) waves: Rect,
    /// Where the list hangs when it is up, and whether that is beside the
    /// front sheet and not in its place.
    pub(super) list: Rect,
    pub(super) split: bool,
}

/// The arrows, the cubes with the slabs beside them, the switch and the waves,
/// at the right of `paper` or in a row under it.
fn controls(width: f32, height: f32, paper: &Rect, wide: bool) -> [Rect; 6] {
    if !wide {
        let side = ((width - 24.0 - 5.0 * CLOSE) / 6.0).min(76.0);
        let y = height - EXIT - side;
        let x = width / 2.0 - 3.0 * side - 2.5 * CLOSE;
        return std::array::from_fn(|i| Rect::new(x + i as f32 * (side + CLOSE), y, side, side));
    }
    // One above the other, smaller in a low window.
    let clear = height - 24.0;
    let side = ((clear - 4.0 * CLOSE) / 5.0).clamp(40.0, 96.0);
    let all = 5.0 * side + 4.0 * CLOSE;
    // Clear of the handle at the window's edge.
    let room = width - paper.x - paper.w - BESIDE_HANDLE;
    let middle = paper.x + paper.w + (room / 2.0 + 4.0).min(146.0);
    let y = (paper.y + paper.h * 0.5 - all / 2.0).min(height - 12.0 - all).max(12.0);
    let row = |i: f32| y + i * (side + CLOSE);
    let one = |i: f32| Rect::new(middle - side / 2.0, row(i), side, side);
    // The two that say how the messages stand are side by side.
    let half = side.min((room - 8.0 - CLOSE) / 2.0);
    let two = |x: f32| Rect::new(x, row(2.0) + (side - half) / 2.0, half, half);
    [one(0.0), one(1.0), two(middle - CLOSE / 2.0 - half), two(middle + CLOSE / 2.0), one(3.0), one(4.0)]
}

impl Layout {
    pub(super) fn new(width: f32, height: f32) -> Self {
        let wide = width >= 860.0;
        // The stack rises above the front sheet and needs the room there.
        let top = (height * 0.21).clamp(76.0, 210.0);
        let bottom = if wide { 58.0 } else { EXIT + 88.0 };
        let side = if wide { (width * 0.18).clamp(140.0, 240.0) } else { 16.0 };
        let paper_w = (width - 2.0 * side).clamp(1.0, 860.0).round();
        // Whole pixels: the live message is laid out on this rectangle.
        let paper = Rect::new(
            ((width - paper_w) / 2.0).round(),
            top.round(),
            paper_w,
            (height - top.round() - bottom).max(1.0),
        );
        let [deeper, nearer, cubes, slabs, lamp, waves] = controls(width, height, &paper, wide);
        // Before the front sheet, over the controls where those are under it.
        let list_w = paper_w.min(620.0).round();
        let foot = if wide { height - EXIT - 24.0 } else { deeper.y - 10.0 };
        let list = Rect::new(((width - list_w) / 2.0).round(), 52.0, list_w, (foot - 52.0).max(1.0));
        Self {
            width,
            height,
            vanish: (width / 2.0, (top * 0.12).round()),
            paper,
            desk: Rect::new(paper.x, paper.y, paper.w, (height - paper.y - if wide { 24.0 } else { EXIT + 8.0 }).max(1.0)),
            back: 0.0,
            deeper,
            nearer,
            cubes,
            slabs,
            lamp,
            waves,
            list,
            split: false,
        }
    }

    /// The window with the list of messages up: beside the open one, which has
    /// the height the stack no longer needs.
    fn listing(width: f32, height: f32) -> Self {
        let mut layout = Self::new(width, height);
        if width < WITH_LIST {
            return layout;
        }
        let list_w = (width * 0.235).clamp(268.0, 400.0).round();
        let right = (width * 0.17).clamp(176.0, 260.0);
        let first = BESIDE_HANDLE + list_w + BESIDE_LIST;
        let paper_w = (width - first - right).min(860.0).floor();
        // In the middle of the window, or as near to it as the list lets it.
        let x = ((width - paper_w) / 2.0).round().max(first).min((width - right - paper_w).floor());
        // The controls keep their height: a second click where the first was
        // brings the stack back.
        let beside = Rect::new(x, layout.paper.y, paper_w, layout.paper.h);
        layout.paper = Rect::new(x, 46.0, paper_w, (height - 46.0 - 30.0).max(1.0).round());
        layout.list = Rect::new(x - BESIDE_LIST - list_w, 34.0, list_w, (height - 34.0 - EXIT - 14.0).max(1.0));
        let [deeper, nearer, cubes, slabs, lamp, waves] = controls(width, height, &beside, true);
        Self { deeper, nearer, cubes, slabs, lamp, waves, split: true, ..layout }
    }

    /// With the list of messages `t` of the way up, which is looked at from
    /// its middle.
    pub(super) fn before_list(mut self, t: f32) -> Self {
        let to = Self::listing(self.width, self.height);
        (self.list, self.split) = (to.list, to.split);
        if t > 0.0 {
            for (own, to) in [
                (&mut self.paper, to.paper),
                (&mut self.deeper, to.deeper),
                (&mut self.nearer, to.nearer),
                (&mut self.cubes, to.cubes),
                (&mut self.slabs, to.slabs),
                (&mut self.lamp, to.lamp),
                (&mut self.waves, to.waves),
            ] {
                *own = if t >= 1.0 { to } else { own.lerp(&to, t) };
            }
            self.vanish.1 += (self.height / 2.0 - self.vanish.1) * t;
        }
        self
    }

    /// The controls, in the order they are counted in.
    pub(super) fn controls(&self) -> [Rect; 6] {
        [self.deeper, self.nearer, self.cubes, self.slabs, self.lamp, self.waves]
    }

    /// With the wall of all messages `t` of the way up: the cubes and the
    /// slabs make way for it, and it is looked at from its middle.
    pub(super) fn before_wall(mut self, t: f32) -> Self {
        if t > 0.0 {
            let wide = self.width >= 860.0;
            let side = if wide { self.deeper.w } else { self.cubes.w };
            let to = |i: f32| {
                let off = (i - 0.5) * (side + CLOSE) - side / 2.0;
                if wide {
                    Rect::new(self.width - side - 20.0, self.height / 2.0 + off, side, side)
                } else {
                    Rect::new(self.width / 2.0 + off, self.height - side - 14.0, side, side)
                }
            };
            (self.cubes, self.slabs) = (self.cubes.lerp(&to(0.0), t), self.slabs.lerp(&to(1.0), t));
            self.vanish.1 += (self.height / 2.0 - self.vanish.1) * t;
        }
        self
    }

    /// The window with a message being written in it.
    pub(super) fn writing(width: f32, height: f32) -> Self {
        let mut layout = Self::new(width, height);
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
    pub(super) fn between(width: f32, height: f32, t: f32) -> Self {
        let mut layout = Self::new(width, height);
        if t > 0.0 {
            let to = Self::writing(width, height);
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
                let listed = l.before_list(1.0);
                for l in [l, listed] {
                    let all = l.controls();
                    for r in all.into_iter().chain([l.paper, l.list, wall.cubes, wall.slabs]) {
                        assert!(r.x >= 0.0 && r.x + r.w <= w, "{w}x{h}: {r:?}");
                        assert!(r.y >= 0.0 && r.y + r.h <= h, "{w}x{h}: {r:?}");
                    }
                    for (i, a) in all.iter().enumerate() {
                        assert!(a.w > 38.0 && a.clip(&l.paper).is_none(), "{w}x{h}: {a:?}");
                        assert!(all[i + 1..].iter().all(|b| a.clip(b).is_none()), "{w}x{h}: {a:?}");
                    }
                }
                assert!(wall.cubes.clip(&wall.slabs).is_none(), "{w}x{h}");
            }
        }
    }

    #[test]
    fn a_message_being_written_has_room_beside_the_other_or_in_front() {
        for w in [420.0, 900.0, 1119.0, 1120.0, 1400.0, 3000.0] {
            let l = Layout::writing(w, 900.0);
            assert!(l.desk.x >= 0.0 && l.desk.x + l.desk.w <= w, "{w}");
            assert_eq!(l.paper.clip(&l.desk).is_none(), l.back == 0.0, "{w}");
            assert_eq!(l.paper.x.fract() + l.paper.w.fract() + l.desk.x.fract(), 0.0);
        }
        assert_eq!(Layout::between(1400.0, 900.0, 0.0), Layout::new(1400.0, 900.0));
        assert_eq!(Layout::between(1400.0, 900.0, 1.0).paper, Layout::writing(1400.0, 900.0).paper);
    }

    /// The message is as large with the list beside it as there is room for,
    /// and in the middle of a window that is wide enough.
    #[test]
    fn the_list_has_room_beside_the_message_or_takes_its_place() {
        for w in [420.0, 900.0, 1059.0, 1060.0, 1280.0, 1700.0, 1920.0, 3440.0] {
            let l = Layout::new(w, 900.0).before_list(1.0);
            assert_eq!(l.split, w >= WITH_LIST);
            assert_eq!(l.paper.clip(&l.list).is_none(), l.split, "{w}");
            assert!(l.list.w > 260.0 && l.paper.w > 380.0, "{w}: {:?} {:?}", l.list, l.paper);
            assert_eq!(l.paper.x.fract() + l.paper.w.fract() + l.paper.h.fract(), 0.0, "{w}");
            if w >= 1900.0 {
                assert_eq!((l.paper.x + l.paper.w / 2.0, l.paper.w), (w / 2.0, 860.0));
            }
        }
        assert_eq!(Layout::new(1400.0, 900.0).before_list(0.0).paper, Layout::new(1400.0, 900.0).paper);
    }

    #[test]
    fn the_same_click_brings_the_stack_back() {
        for w in [1060.0, 1280.0, 1500.0, 1920.0, 3440.0] {
            let l = Layout::new(w, 900.0);
            let (a, b) = (l.slabs, l.before_list(1.0).slabs);
            assert!(b.contains(a.x + a.w / 2.0, a.y + a.h / 2.0), "{w}: {a:?} {b:?}");
        }
    }

    /// Or the square corners of the live message would stand out.
    const _: () = assert!(PAPER_EDGE >= RADIUS);

    #[test]
    fn a_sheet_is_gone_once_it_has_passed() {
        assert_eq!(pose_at(-1.0).alpha, 0.0);
        assert_eq!(pose_at(DEEPEST as f32).alpha, 0.0);
    }
}
