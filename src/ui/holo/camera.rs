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
/// The line in the account's color round a sheet, and how round its corners
/// are. The strip is tall enough to clear them.
pub(super) const BORDER: f32 = 3.0;
pub(super) const RADIUS: f32 = 18.0;

/// A sheet without its strip and its line.
pub(super) fn under_edge(paper: &Rect) -> Rect {
    Rect::new(paper.x + BORDER, paper.y + PAPER_EDGE, paper.w - 2.0 * BORDER, paper.h - PAPER_EDGE - BORDER)
}

/// A sheet without its line, for one that has no strip.
pub(super) fn within_line(paper: &Rect) -> Rect {
    Rect::new(paper.x + BORDER, paper.y + BORDER, paper.w - 2.0 * BORDER, paper.h - 2.0 * BORDER)
}

/// From this width on, what is being written lies beside the message it
/// answers; in a narrower window it lies in front of it.
const SIDE_BY_SIDE: f32 = 1120.0;

/// As far down as the Exit button reaches, and the room between the controls.
const EXIT: f32 = 56.0;
const CLOSE: f32 = 8.0;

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
    /// The cubes under them, which bring up the wall of all messages.
    pub(super) cubes: Rect,
    /// The switch under those between light and dark sheets.
    pub(super) lamp: Rect,
}

impl Layout {
    pub(super) fn new(width: f32, height: f32) -> Self {
        let wide = width >= 860.0;
        // The stack rises above the front sheet and needs the room there.
        let top = (height * 0.21).clamp(76.0, 210.0);
        let bottom = if wide { 58.0 } else { 120.0 };
        let side = if wide { 140.0 } else { 16.0 };
        let paper_w = (width - 2.0 * side).clamp(1.0, 860.0).round();
        // Whole pixels: the live message is laid out on this rectangle.
        let paper = Rect::new(
            ((width - paper_w) / 2.0).round(),
            top.round(),
            paper_w,
            (height - top.round() - bottom).max(1.0),
        );
        let controls: [Rect; 4] = if wide {
            // One above the other, smaller in a low window, and clear of the
            // Exit button.
            let clear = height - EXIT - 12.0;
            let side = ((clear - 3.0 * CLOSE) / 4.0).clamp(40.0, 96.0);
            let all = 4.0 * side + 3.0 * CLOSE;
            let x = paper.x + paper.w + ((width - paper.x - paper.w) / 2.0).min(110.0) - side / 2.0;
            let y = (paper.y + paper.h * 0.5 - all / 2.0).min(height - 12.0 - all).max(EXIT);
            std::array::from_fn(|i| Rect::new(x, y + i as f32 * (side + CLOSE), side, side))
        } else {
            let (side, y) = (76.0, height - 108.0);
            let x = width / 2.0 - 2.0 * side - 1.5 * CLOSE;
            std::array::from_fn(|i| Rect::new(x + i as f32 * (side + CLOSE), y, side, side))
        };
        let [deeper, nearer, cubes, lamp] = controls;
        Self {
            width,
            height,
            vanish: (width / 2.0, (top * 0.12).round()),
            paper,
            desk: Rect::new(paper.x, paper.y, paper.w, (height - paper.y - 24.0).max(1.0)),
            back: 0.0,
            deeper,
            nearer,
            cubes,
            lamp,
        }
    }

    /// With the wall of all messages `t` of the way up: the cubes make way
    /// for it, and it is looked at from its middle.
    pub(super) fn before_wall(mut self, t: f32) -> Self {
        if t > 0.0 {
            let side = self.cubes.w;
            let to = if self.width >= 860.0 {
                Rect::new(self.width - side - 20.0, self.height / 2.0 - side / 2.0, side, side)
            } else {
                Rect::new((self.width - side) / 2.0, self.height - side - 14.0, side, side)
            };
            self.cubes = self.cubes.lerp(&to, t);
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
                for r in [l.paper, l.deeper, l.nearer, l.cubes, l.lamp, l.before_wall(1.0).cubes] {
                    assert!(r.x >= 0.0 && r.x + r.w <= w, "{w}x{h}: {r:?}");
                    assert!(r.y >= 0.0 && r.y + r.h <= h, "{w}x{h}: {r:?}");
                }
                for (a, b) in [(l.paper, l.deeper), (l.paper, l.lamp), (l.deeper, l.nearer), (l.nearer, l.cubes), (l.cubes, l.lamp)] {
                    assert!(a.clip(&b).is_none(), "{w}x{h}: {a:?} {b:?}");
                }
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

    /// Or the square corners of the live message would stand out.
    #[test]
    fn the_strip_clears_the_round_corners() {
        let down = RADIUS - PAPER_EDGE;
        let inset = RADIUS - (RADIUS * RADIUS - down * down).sqrt();
        assert!(inset < BORDER);
    }

    #[test]
    fn a_sheet_is_gone_once_it_has_passed() {
        assert_eq!(pose_at(-1.0).alpha, 0.0);
        assert_eq!(pose_at(DEEPEST as f32).alpha, 0.0);
    }
}
