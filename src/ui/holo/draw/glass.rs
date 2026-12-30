//! What of the room is needed a second time. The sheets one sees through show
//! the room behind them and nothing else, so that is put aside before any of
//! them is drawn: only where one of them comes to lie, and not at all while
//! there is none, which with a message open is most of the time.

use std::cell::Cell;
use std::time::{Duration, Instant};

use super::{Painter, View};
use crate::ui::holo::camera::{Layout, Pose, Rect, EYE};
use crate::ui::holo::gl::{Canvas, Gl};

/// A canvas nothing was drawn on for this long goes: it may be wanted again
/// any moment, but on a 4K screen it is 33 MB.
const UNUSED: Duration = Duration::from_secs(3);

/// A canvas as large as the window, for as long as it is of use.
#[derive(Default)]
pub(super) struct Spare {
    pub(super) canvas: Option<Canvas>,
    used: Option<Instant>,
}

impl Spare {
    /// Get it ready in this size.
    pub(super) fn want(&mut self, gl: &Gl, (w, h): (i32, i32)) -> Result<&Canvas, String> {
        self.used = Some(Instant::now());
        crate::ui::holo::live::fit(gl, &mut self.canvas, w, h, 0)?;
        self.canvas.as_ref().ok_or_else(|| "no canvas".into())
    }

    /// It is not wanted now.
    pub(super) fn rest(&mut self, gl: &Gl) {
        if self.used.is_none_or(|at| at.elapsed() > UNUSED) {
            self.drop(gl);
        }
    }

    pub(super) fn drop(&mut self, gl: &Gl) {
        if let Some(canvas) = self.canvas.take() {
            gl.drop_canvas(canvas);
        }
    }
}

/// While the sheets are gone through without being drawn: the part of the
/// window that is seen through any of them, left, top, right and bottom.
#[derive(Default)]
pub(super) struct Tally {
    pub(super) on: Cell<bool>,
    part: Cell<Option<[f32; 4]>>,
}

impl Tally {
    pub(super) fn add(&self, [left, top, right, bottom]: [f32; 4]) {
        let [l, t, r, b] = self.part.get().unwrap_or([f32::MAX, f32::MAX, f32::MIN, f32::MIN]);
        self.part.set(Some([l.min(left), t.min(top), r.max(right), b.max(bottom)]));
    }
}

/// The part of the window a sheet covers, as sheet.vert has it, or a little
/// more: it is bent between the points that are looked at.
pub(super) fn covers(layout: &Layout, rect: &Rect, pose: &Pose) -> [f32; 4] {
    const ROWS: i32 = 12;
    let ((st, ct), (sy, cy), (sr, cr)) = (pose.tilt.sin_cos(), pose.turn.sin_cos(), pose.roll.sin_cos());
    let mut all = [f32::MAX, f32::MAX, f32::MIN, f32::MIN];
    for n in 0..=ROWS {
        let t = n as f32 / ROWS as f32;
        for side in [-0.5, 0.5] {
            let (x, y, z) = (side * rect.w, (t - 0.5) * rect.h, pose.bend * (std::f32::consts::PI * t).sin());
            let (y, z) = (y * ct - z * st, y * st + z * ct);
            let (x, z) = (x * cy + z * sy, z * cy - x * sy);
            let (x, y) = (x * cr - y * sr, x * sr + y * cr);
            let (x, y) = (x + rect.x + 0.5 * rect.w, y + rect.y + 0.5 * rect.h);
            let away = ((EYE - z - pose.z) / EYE).max(0.05);
            let (x, y) = (layout.vanish.0 + (x - layout.vanish.0) / away, layout.vanish.1 + (y - layout.vanish.1) / away);
            all = [all[0].min(x), all[1].min(y), all[2].max(x), all[3].max(y)];
        }
    }
    let more = 6.0 + 0.02 * (all[3] - all[1]);
    [all[0] - more, all[1] - more, all[2] + more, all[3] + more]
}

/// `part` of a window so high, in the pixels of a buffer that has its first
/// row at the bottom: a corner and a size, or nothing if none of it shows.
fn pixels([left, top, right, bottom]: [f32; 4], high: f32, scale: f32, (w, h): (i32, i32)) -> Option<[i32; 4]> {
    let at = |v: f32, most: i32| (v.clamp(-1e6, 1e6) as i32).clamp(0, most);
    let (x, x2) = (at((left * scale).floor(), w), at((right * scale).ceil(), w));
    let (y, y2) = (at(((high - bottom) * scale).floor(), h), at(((high - top) * scale).ceil(), h));
    (x < x2 && y < y2).then_some([x, y, x2 - x, y2 - y])
}

impl Painter {
    /// Put aside what `sheets` will be seen through to show, of what has been
    /// drawn so far.
    pub(super) fn put_aside(&mut self, view: &View) -> Result<(), String> {
        self.tally.part.set(None);
        self.tally.on.set(true);
        self.draw_sheets(view);
        self.tally.on.set(false);
        let scale = view.size.0 as f32 / view.layout.width;
        let part = self.tally.part.get().and_then(|p| pixels(p, view.layout.height, scale, view.size));
        let Some(part) = part else {
            self.bare.rest(&self.gl);
            return Ok(());
        };
        if self.bare.canvas.as_ref().is_none_or(|c| (c.picture.width, c.picture.height) != view.size) {
            // Making it is done on another canvas than the one drawn on.
            let on = self.gl.drawn_on();
            let made = self.bare.want(&self.gl, view.size).map(|_| ());
            self.gl.draw_on(on, view.size);
            made?;
        }
        let bare = self.bare.want(&self.gl, view.size)?;
        self.gl.take_part(&bare.picture, part);
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_sheet_that_stands_upright_covers_its_own_place() {
        let layout = Layout::new(1600.0, 900.0);
        let rect = Rect::new(400.0, 100.0, 600.0, 700.0);
        let [left, top, right, bottom] = covers(&layout, &rect, &Pose::default());
        for (is, at) in [(left, 400.0), (top, 100.0), (1000.0, right), (800.0, bottom)] {
            assert!(is <= at && at - is < 25.0, "{is} {at}");
        }
        // The same as the layout says of one farther back.
        let far = Pose { z: -400.0, ..Pose::default() };
        let (is, at) = (covers(&layout, &rect, &far), layout.project_rect(&rect, far.z));
        assert!(is[0] <= at.x && is[1] <= at.y && is[2] >= at.x + at.w && is[3] >= at.y + at.h, "{is:?} {at:?}");
        assert!(at.x - is[0] < 25.0);
        // One that is bent and leans reaches farther than one that is not.
        let bent = Pose { bend: 90.0, tilt: 0.4, ..far };
        assert_ne!(covers(&layout, &rect, &bent), is);
    }

    #[test]
    fn its_pixels_are_counted_from_the_bottom() {
        assert_eq!(pixels([10.0, 20.0, 110.0, 60.0], 100.0, 2.0, (400, 200)), Some([20, 80, 200, 80]));
        assert_eq!(pixels([-50.0, -50.0, 900.0, 900.0], 100.0, 2.0, (400, 200)), Some([0, 0, 400, 200]));
        assert_eq!(pixels([500.0, 0.0, 600.0, 50.0], 100.0, 2.0, (400, 200)), None);
    }
}
