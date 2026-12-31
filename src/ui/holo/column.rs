//! How the list at the left of the open message hangs: slips one under the
//! other, or cards some abreast, which is a slip to a row or more. Those
//! scrolled past an end of it lie there on a pile, the last on top. Only
//! places here: what moves from one to the other is the reel's (`reel`).

use std::ops::Range;

use super::camera::{smooth, Layout, Pose, Rect};
use super::scene::Placed;

/// How high a slip is, and what lies between two.
pub(super) const HIGH: f32 = 84.0;
const GAP: f32 = 17.0;
/// What lies between two cards, how high the picture on one is for its width,
/// and the room for what is written under that.
const APART: f32 = 14.0;
const PICTURE: f32 = 0.74;
pub(super) const WORDS: f32 = 42.0;
/// What is free above and below it all.
pub(super) const FREE: f32 = 12.0;
/// How much of a pile looks out from behind its top slip once many lie there,
/// how soon it is nearly that, in slips, and how many are drawn.
pub(super) const PILE: f32 = 44.0;
const SOON: f32 = 3.2;
pub(super) const PILED: f32 = 8.0;
/// How far off from the pile a slip begins to slow down, in slips, and how
/// far each lies behind the one on it.
const LANDS: f32 = 0.30;
const BEHIND: f32 = 21.0;
/// How deep a slip lies on a pile when there is not much to see of it.
const HIDDEN: f32 = 0.7;
/// How much further a pile looks out that spreads.
const SPREAD: f32 = 0.55;
/// How far the list is turned to the one who reads it: slips each for itself,
/// cards all as one.
const TURNED: f32 = 0.17;
const TURNED_AS_ONE: f32 = 0.06;

/// How the slips hang in a window.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Column {
    pub(super) list: Rect,
    /// It hangs beside the open message and not in its place.
    pub(super) split: bool,
    /// How many hang side by side. More than one is of cards.
    pub(super) across: usize,
    /// How wide and high each is, and what lies between two of them.
    pub(super) wide: f32,
    pub(super) high: f32,
    pub(super) gap: f32,
    /// Where the lines of depth meet.
    vanish: (f32, f32),
}

impl Column {
    pub(super) fn new(layout: &Layout) -> Self {
        let Layout { list, split, across, vanish, .. } = *layout;
        let (wide, high, gap) = if across > 1 {
            let wide = ((list.w - (across - 1) as f32 * APART) / across as f32).floor();
            (wide, (PICTURE * wide + WORDS).round(), APART)
        } else {
            (list.w, HIGH, GAP)
        };
        Self { list, split, across, wide, high, gap, vanish }
    }

    pub(super) fn cards(&self) -> bool {
        self.across > 1
    }

    /// From the top of a row to that of the next.
    pub(super) fn row(&self) -> f32 {
        self.high + self.gap
    }

    /// The row and the place in that of the one at `index`.
    pub(super) fn cell(&self, index: usize) -> (usize, usize) {
        (index / self.across, index % self.across)
    }

    pub(super) fn rows(&self, total: usize) -> usize {
        total.div_ceil(self.across)
    }

    /// How far to the right of the first the one at that place hangs.
    pub(super) fn aside(&self, place: usize) -> f32 {
        place as f32 * (self.wide + self.gap)
    }

    /// How far the list of so many `rows` can be scrolled: until the last
    /// lies at its foot and nothing under it.
    pub(super) fn most(&self, rows: usize) -> f64 {
        let all = rows as f64 * f64::from(self.row()) - f64::from(self.gap);
        let room = f64::from(self.list.h - 2.0 * FREE);
        if all <= room {
            return 0.0;
        }
        // The pile over it takes some of the room, which itself goes by how
        // far it is scrolled.
        (0..4).fold(0.0, |most, _| all - room + f64::from(peek((most / f64::from(self.row())) as f32)))
    }

    /// The top of a row, and how many rows past the ends of the list it is:
    /// below 0 on the upper pile, over 0 on the lower one.
    pub(super) fn place(&self, at: f64, scroll: f64, rows: usize) -> (f32, f32) {
        let row = f64::from(self.row());
        // How many lie on the upper pile, and how many on the lower.
        let above = (scroll / row).max(0.0);
        let first = f64::from(self.list.y + FREE + peek(above as f32));
        let foot = f64::from(self.list.y + self.list.h - FREE - self.high);
        let below = ((first - foot) / row + (rows as f64 - 1.0) - above).max(0.0);
        let last = foot - f64::from(peek(below as f32));
        let y = first + (at - above) * row;
        let (up, down) = ((at - above) as f32, ((last - y) / row) as f32);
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

    /// How far it is scrolled with the one at `index` in its middle.
    pub(super) fn centered(&self, index: usize, total: usize) -> f64 {
        let row = f64::from(self.row());
        let to = self.cell(index).0 as f64 * row + f64::from(self.high / 2.0 + FREE - self.list.h / 2.0);
        // Again with the pile there is then.
        let to = to + f64::from(peek((to.max(0.0) / row) as f32));
        to.clamp(0.0, self.most(self.rows(total)))
    }

    /// The slips in view, those on the piles too, and those `beyond` so many
    /// heights of the list.
    pub(super) fn visible(&self, scroll: f64, total: usize, beyond: f32) -> Range<usize> {
        let row = f64::from(self.row());
        let more = f64::from(PILED) + f64::from(beyond * self.list.h) / row;
        let from = (scroll / row - more).floor().max(0.0) as usize;
        let to = ((scroll + f64::from(self.list.h)) / row + more).ceil().max(0.0) as usize;
        (from * self.across).min(total)..(to * self.across).min(total)
    }

    /// The slips that hang free between the piles, for all to see.
    pub(super) fn clear(&self, scroll: f64, total: usize) -> Range<usize> {
        let rows = self.rows(total);
        let seen = self.visible(scroll, total, 0.0);
        let past = |i: &usize| self.place(self.cell(*i).0 as f64, scroll, rows).1;
        let from = seen.clone().find(|i| past(i) > -HIDDEN).unwrap_or(seen.start);
        let to = seen.clone().rev().find(|i| past(i) < HIDDEN).map_or(seen.end, |i| i + 1);
        from..to.max(from)
    }

    /// The slip whose place that is, `aside` from the first of its row: turned
    /// to the reader, or on a pile, which `spread`s so much. No two lie quite
    /// alike there.
    pub(super) fn hang(&self, (y, past): (f32, f32), aside: f32, spread: f32, chance: (f32, f32)) -> Placed {
        let (deep, up) = (past.abs(), past.signum());
        let on = smooth(0.0, 1.0, deep);
        let z = -BEHIND * deep.min(PILED);
        let out = peek(deep) * (1.0 + SPREAD * spread * smooth(0.0, 3.0, deep));
        // Of a slip that looks smaller, the edge that looks out is the one
        // that counts.
        let size = Layout::scale_at(z);
        let middle = y + self.high / 2.0 + up * (out + (1.0 - size) * self.high / 2.0);
        let turn = match (self.split, self.cards()) {
            (false, _) => 0.0,
            (true, false) => TURNED,
            (true, true) => TURNED_AS_ONE,
        };
        // Those abreast are in one plane, whose right edge is farther off.
        let off = if self.cards() { aside + (self.wide - self.list.w) / 2.0 } else { 0.0 };
        let deeper = z - off * turn.sin();
        // Farther off it would show nearer to the middle of the window: it
        // stays in line with the others.
        let (across, down) = self.vanish;
        let from = |to: f32, seen: f32, size: f32| to + (seen - to) / size;
        let shown = Layout::scale_at(deeper);
        let side = self.list.x + aside + (1.0 - shown) * self.wide / 2.0 + 4.0 * on * chance.0;
        let rect = Rect::new(from(across, side, shown), from(down, middle, size) - self.high / 2.0, self.wide, self.high);
        let pose = Pose {
            z: deeper,
            tilt: up * 0.05 * on,
            turn,
            roll: 0.011 * on * chance.1,
            alpha: 1.0 - smooth(PILED - 1.5, PILED, deep),
            fog: 0.34 * (1.0 - (-0.30 * deep).exp()),
            ..Pose::default()
        };
        Placed { rect, pose, paper: 1.0 }
    }

    /// `at` nearer to the eye by so much, and yet where it was: with others
    /// abreast it has no room to move off to the side.
    pub(super) fn bring(&self, at: &mut Placed, nearer: f32) {
        let was = Layout::scale_at(at.pose.z);
        at.pose.z += nearer;
        let k = was / Layout::scale_at(at.pose.z);
        let held = |from: f32, half: f32, to: f32| to + (from + half - to) * k - half;
        at.rect.x = held(at.rect.x, at.rect.w / 2.0, self.vanish.0);
        at.rect.y = held(at.rect.y, at.rect.h / 2.0, self.vanish.1);
    }

    /// Where a key leads that goes `aside` or `down` from `index`. One that
    /// goes down past the last row's end stops at that end.
    pub(super) fn led(&self, index: usize, (aside, down): (i32, i32), total: usize) -> Option<usize> {
        let last = total.checked_sub(1)?;
        let to = index as i64 + i64::from(aside) + i64::from(down) * self.across as i64;
        if to < 0 {
            return None;
        }
        let to = to as usize;
        (to <= last || self.cell(index).0 < self.cell(last).0).then_some(to.min(last))
    }
}

/// How far the slip so deep in a pile looks out from under the top one. There
/// is more to see of the first few, and the pile stops growing by and by.
pub(super) fn peek(deep: f32) -> f32 {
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

#[cfg(test)]
mod tests {
    use super::*;

    fn at(w: f32, h: f32) -> (Layout, Column) {
        let layout = Layout::cut(w, h, 1060.0).before_list(1.0, true);
        (layout, Column::new(&layout))
    }

    #[test]
    fn there_are_as_many_cards_abreast_as_the_window_is_wide() {
        for (w, across) in [(420.0, 2), (700.0, 3), (1060.0, 2), (1200.0, 2), (1280.0, 3), (1440.0, 3), (1920.0, 3), (2560.0, 4), (3440.0, 4), (3840.0, 4)] {
            let (layout, column) = at(w, 900.0);
            assert_eq!(column.across, across, "{w}");
            assert!(column.wide > 100.0 && column.wide < 210.0, "{w}: {column:?}");
            assert!(!column.split || layout.paper.w > 470.0, "{w}: {:?}", layout.paper);
        }
        assert_eq!(Column::new(&Layout::new(1920.0, 900.0).before_list(1.0, false)).across, 1);
    }

    /// Side by side they fill the list, and none lies on another or on the
    /// sheet.
    #[test]
    fn the_cards_hang_beside_each_other() {
        for (w, h) in [(420.0, 800.0), (1100.0, 700.0), (1400.0, 900.0), (1920.0, 1080.0), (3440.0, 1400.0)] {
            let (layout, column) = at(w, h);
            let seen: Vec<Rect> = (0..column.across * 2)
                .map(|i| {
                    let (row, place) = column.cell(i);
                    let card = column.hang(column.place(row as f64, 0.0, 400), column.aside(place), 0.0, (0.0, 0.0));
                    layout.project_rect(&card.rect, card.pose.z)
                })
                .collect();
            for (i, a) in seen.iter().enumerate() {
                assert!(a.x >= 0.0 && a.x + a.w <= w, "{w}: {a:?}");
                assert!(!column.split || a.x + a.w < layout.paper.x, "{w}: {a:?}");
                assert!(seen[i + 1..].iter().all(|b| a.clip(b).is_none()), "{w}: {a:?}");
            }
            assert!((seen[1].x - seen[0].x - column.wide - APART).abs() < 5.0, "{w}: {seen:?}");
        }
    }

    #[test]
    fn a_key_leads_up_down_and_across() {
        let (_, column) = at(1400.0, 900.0);
        let led = |from, way| column.led(from, way, 8);
        assert_eq!([led(4, (0, 1)), led(4, (0, -1)), led(4, (1, 0)), led(4, (-1, 0))], [Some(7), Some(1), Some(5), Some(3)]);
        assert_eq!([led(5, (0, 1)), led(7, (0, 1)), led(7, (1, 0))], [Some(7), None, None]);
        assert_eq!([led(1, (0, -1)), led(0, (-1, 0)), column.led(0, (0, 1), 0)], [None; 3]);
    }

    #[test]
    fn a_row_that_is_not_full_counts() {
        let (_, column) = at(1400.0, 900.0);
        assert_eq!((column.rows(0), column.rows(1), column.rows(3), column.rows(4)), (0, 1, 1, 2));
        assert_eq!(column.visible(0.0, 4, 0.0), 0..4);
    }

    #[test]
    fn those_on_the_piles_are_not_in_the_clear() {
        for (w, h) in [(420.0, 800.0), (1400.0, 900.0), (3440.0, 1400.0)] {
            let (_, column) = at(w, h);
            let most = column.most(column.rows(400));
            for scroll in [0.0, most * 0.4, most] {
                let (clear, seen) = (column.clear(scroll, 400), column.visible(scroll, 400, 0.0));
                assert!(seen.start <= clear.start && clear.end <= seen.end && !clear.is_empty(), "{clear:?} {seen:?}");
                let rows = clear.len().div_ceil(column.across) as f32;
                assert!(rows <= (column.list.h / column.row()).ceil() + 1.0, "{w} {scroll}: {clear:?}");
            }
            assert_eq!((column.clear(0.0, 400).start, column.clear(most, 400).end), (0, 400));
            assert_eq!(column.clear(0.0, 2), 0..2);
            assert_eq!(column.clear(0.0, 0), 0..0);
        }
    }
}
