//! Where everything stands in Magic Focus Mode: the room's perspective,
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
pub(super) const PAPER_EDGE: f32 = 14.0;

/// A sheet without its strip.
pub(super) fn under_edge(paper: &Rect) -> Rect {
    Rect::new(paper.x, paper.y + PAPER_EDGE, paper.w, paper.h - PAPER_EDGE)
}

/// The window laid out for the mode.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Layout {
    pub(super) width: f32,
    pub(super) height: f32,
    /// Where the lines of depth meet.
    pub(super) vanish: (f32, f32),
    /// The front sheet.
    pub(super) paper: Rect,
    /// The two arrows: deeper into the stack, and back out of it.
    pub(super) deeper: Rect,
    pub(super) nearer: Rect,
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
        let (deeper, nearer) = if wide {
            let x = paper.x + paper.w + ((width - paper.x - paper.w) / 2.0).min(110.0) - 48.0;
            let y = paper.y + paper.h * 0.5;
            (Rect::new(x, y - 100.0, 96.0, 96.0), Rect::new(x, y + 4.0, 96.0, 96.0))
        } else {
            let y = height - 108.0;
            (
                Rect::new(width / 2.0 - 84.0, y, 76.0, 76.0),
                Rect::new(width / 2.0 + 8.0, y, 76.0, 76.0),
            )
        };
        Self {
            width,
            height,
            vanish: (width / 2.0, (top * 0.12).round()),
            paper,
            deeper,
            nearer,
        }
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
                for r in [l.paper, l.deeper, l.nearer] {
                    assert!(r.x >= 0.0 && r.x + r.w <= w, "{w}x{h}: {r:?}");
                    assert!(r.y >= 0.0 && r.y + r.h <= h, "{w}x{h}: {r:?}");
                }
                assert!(l.paper.clip(&l.deeper).is_none(), "{w}x{h}");
            }
        }
    }

    #[test]
    fn a_sheet_is_gone_once_it_has_passed() {
        assert_eq!(pose_at(-1.0).alpha, 0.0);
        assert_eq!(pose_at(DEEPEST as f32).alpha, 0.0);
    }
}
