//! The sheet under the pointer, pulled up out of the stack until its heading
//! can be read and clicked: how far it comes, and how those behind it make
//! way.

use super::camera::{smooth, Layout};
use super::scene::{Placed, Sheet};

/// How much of a raised sheet shows above the one before it, in window
/// pixels: the subject, and who sent it when.
pub(super) const HEADING: f32 = 58.0;
/// As far up as one is raised: clear of the handle at the top edge, and in a
/// narrow window of the Exit button.
const TOP: f32 = 30.0;
const TOP_NARROW: f32 = 54.0;
/// A sheet from far back comes nearer until it shows this large, or its
/// heading would not have room for a subject.
const SCALE: f32 = 0.62;
/// Those behind stay in the window.
const LAST: f32 = 6.0;

/// A raised sheet's heading, in window pixels.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Heading {
    pub(super) width: f32,
    /// Down to where the next sheet covers it.
    pub(super) shows: f32,
    /// And with the blank paper below, down to the front sheet.
    pub(super) height: f32,
    /// How large the sheet is by then.
    pub(super) scale: f32,
}

/// Where the top of the sheet at `slot` comes to show.
fn top_of(layout: &Layout, slot: f32) -> f32 {
    let highest = if layout.width < 860.0 { TOP_NARROW } else { TOP };
    let rest = layout.top_at(slot);
    (layout.top_at((slot - 1.0).max(0.0)) - HEADING).max(highest).min(rest)
}

/// The heading of the sheet at `slot`, for when it is up.
pub(super) fn heading(layout: &Layout, slot: f32) -> Heading {
    let scale = Layout::scale_at(super::camera::pose_at(slot).z).max(SCALE);
    let top = top_of(layout, slot);
    Heading {
        width: layout.paper.w * scale,
        shows: layout.top_at((slot - 1.0).max(0.0)) - top,
        height: layout.paper.y - top + 10.0,
        scale,
    }
}

/// How much of its way a sheet has come: slow in and slow out.
pub(super) fn come(sheet: &Sheet) -> f32 {
    smooth(0.0, 1.0, sheet.raised) * smooth(0.0, 0.6, sheet.slot)
}

/// Pull the raised ones of `all` up, the deepest first in it, and those
/// behind them along. `most` is how much of that there is to be.
pub(super) fn raise(layout: &Layout, most: f32, all: &mut [(&Sheet, Placed)]) {
    // How far the sheets behind have been pushed up by now, and the farthest
    // any one of them would push.
    let (mut pushed, mut farthest) = (0.0_f32, 0.0_f32);
    for (sheet, placed) in all.iter_mut().rev() {
        let up = come(sheet) * most;
        if (up <= 0.0 && pushed <= 0.0) || sheet.is_leaving() || sheet.slot < 0.0 {
            continue;
        }
        let pose = &mut placed.pose;
        let rest = layout.project(0.0, placed.rect.y, pose.z).1;
        if up > 0.0 {
            let own = rest - top_of(layout, sheet.slot);
            farthest = farthest.max(own);
            // One going down as the next comes up add up to one of them, so
            // that the pointer stays on what it is on.
            pushed = (pushed + own * up).min(farthest);
        }
        pose.z += (Layout::depth_of(SCALE).max(pose.z) - pose.z) * up;
        pose.fog *= 1.0 - up;
        pose.blur *= 1.0 - up;
        pose.alpha += (1.0 - pose.alpha) * up;
        let top = (rest - pushed).max(rest.min(LAST));
        let vanish = layout.vanish.1;
        placed.rect.y = vanish + (top - vanish) / Layout::scale_at(pose.z);
    }
}
