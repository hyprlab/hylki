//! Holo Mode's icon in the account rail: a stack of sheets, gray like
//! the icons beside it. Under the pointer it takes on a mesh of rainbow
//! colors that wander slowly and blend, with a little of their light around
//! it, eased in and out as the unified button's ring is (see `unified_ring`).
//!
//! Meanwhile the sheets move back, one place after the other: the last one
//! goes out of sight, and comes in again as the first. They do so at an easy
//! pace under the pointer, and faster while the mode is on its way. Its
//! name beside it says that too (see `holo_label`).

use std::cell::RefCell;

use gtk::cairo;
use gtk::prelude::*;

use super::holo_label;
use super::unified_ring::{follow_hover, set_busy, Motion, Tick};

const SIZE: i32 = 16;
/// How far the light reaches past the sheets, the faint layers it is made
/// of, and the first one's strength; the rest fade from it, so that the
/// light has no edge where it ends.
const GLOW: f64 = 6.5;
const GLOW_LAYERS: usize = 13;
const GLOW_STRENGTH: f64 = 0.045;
/// The room around the icon the light is drawn in.
const MARGIN: i32 = 7;
/// Slower than the ring: these colors are over the whole icon.
const TURN_SECS: f64 = 7.0;
/// The time the colors and their light take to come on or go, at an even
/// pace: held back at either end, they seem to wait and then jump.
const EASE_SECS: f64 = 0.32;
/// `.folder-icon`'s opacity, which the icons beside it have.
const GRAY: f64 = 0.75;

/// Red, green and blue, 0 to 1.
type Color = (f64, f64, f64);

/// The mesh: each point's color and where it is at home, with the icon's
/// middle at 0 and its edges at 1. Neighbors are close in hue, since
/// opposite colors blend to gray.
const MESH: [(Color, (f64, f64)); 7] = [
    ((1.00, 0.24, 0.42), (-0.85, -0.55)),
    ((1.00, 0.56, 0.12), (0.10, -0.95)),
    ((0.98, 0.82, 0.10), (0.90, -0.30)),
    ((0.14, 0.82, 0.44), (0.70, 0.75)),
    ((0.10, 0.60, 1.00), (-0.05, 0.60)),
    ((0.62, 0.30, 0.98), (-0.90, 0.60)),
    ((1.00, 0.36, 0.66), (-0.10, -0.15)),
];
/// How far a point wanders from its home.
const WANDER: f64 = 0.42;

/// A sheet: x, y, width, height, corner radius.
type Sheet = [f64; 5];

/// The sheets, back to front.
const SHEETS: [Sheet; 3] = [[5.0, 1.0, 6.0, 1.5, 0.75], [3.125, 3.75, 9.75, 1.75, 0.875], [1.0, 7.0, 14.0, 8.0, 2.0]];
/// Where the last one goes out of sight.
const GONE: Sheet = [6.9, -0.45, 2.2, 0.2, 0.1];
/// Between the first sheet and the one behind it, and how far below its
/// place a new first one begins to show.
const GAP: f64 = 1.5;
const BELOW: f64 = 1.5;

thread_local! {
    static MOTION: Motion = Motion::new(TURN_SECS, EASE_SECS).playful();
    /// The icons there are: the rail is built anew on every pick, and the
    /// floating sidebar has one too.
    static ICONS: RefCell<Vec<(gtk::glib::WeakRef<gtk::DrawingArea>, Tick)>> = const { RefCell::new(Vec::new()) };
}

/// Holo Mode is on its way, or is not any more: the sheets in its icon go
/// round until then.
pub(crate) fn holo_comes(on: bool) {
    ICONS.with_borrow_mut(|icons| {
        icons.retain(|(drawing, _)| drawing.upgrade().is_some());
        for (drawing, tick) in icons.iter() {
            if let Some(drawing) = drawing.upgrade() {
                set_busy(&MOTION, tick, &drawing, on);
            }
        }
    });
    holo_label::say_loading(on);
}

/// It is there, over the whole window: the icon is at rest when that is seen
/// again.
pub(crate) fn holo_came() {
    MOTION.with(Motion::drop_round);
    holo_label::leave();
}

pub(super) fn is_coming() -> bool {
    MOTION.with(Motion::is_busy)
}

/// Whether the window may be held up for a moment without the sheets being
/// seen to stop halfway.
pub(crate) fn holo_icon_pauses() -> bool {
    MOTION.with(Motion::is_between_rounds)
}

/// The icon, which lights up while the pointer is on `over`.
pub(super) fn holo_icon(over: &impl IsA<gtk::Widget>) -> gtk::Widget {
    let place = gtk::Box::new(gtk::Orientation::Horizontal, 0);
    place.set_size_request(SIZE, SIZE);
    let drawing = gtk::DrawingArea::new();
    drawing.set_can_target(false);
    drawing.set_draw_func(|area, cr, _, _| {
        let (angle, level, round) = MOTION.with(|m| (m.angle(), m.even(), m.round()));
        // A picture that cannot be drawn is no icon, and no more than that.
        let _ = draw(cr, &area.color(), angle, level, round);
    });
    let overlay = gtk::Overlay::new();
    overlay.set_halign(gtk::Align::Center);
    overlay.set_valign(gtk::Align::Center);
    overlay.set_child(Some(&place));
    overlay.add_overlay(&drawing);
    overlay.connect_get_child_position(|_, _| {
        let side = SIZE + 2 * MARGIN;
        Some(gtk::gdk::Rectangle::new(-MARGIN, -MARGIN, side, side))
    });
    let tick = follow_hover(&MOTION, over, &drawing);
    ICONS.with_borrow_mut(|icons| {
        icons.retain(|(drawing, _)| drawing.upgrade().is_some());
        icons.push((drawing.downgrade(), tick));
    });
    overlay.upcast()
}

fn draw(cr: &cairo::Context, gray: &gtk::gdk::RGBA, angle: f64, level: f64, round: f64) -> Result<(), cairo::Error> {
    cr.translate(f64::from(MARGIN), f64::from(MARGIN));
    let [r, g, b, a] = [gray.red(), gray.green(), gray.blue(), gray.alpha()].map(f64::from);
    let gray_alpha = a * GRAY;
    let sheets = sheets_at(round);
    if level <= 0.0 {
        cr.set_source_rgba(r, g, b, gray_alpha);
        sheets[..3].iter().for_each(|(sheet, _)| trace(cr, sheet));
        return cr.fill();
    }
    // The mesh shows through the sheets, and faintly through the lines
    // drawn wider and wider around them.
    cr.push_group();
    cr.set_line_join(cairo::LineJoin::Round);
    // The light of the three there were goes over into that of the three
    // there will be: both are one line around them all, so that it is no
    // brighter where theirs meet.
    for (three, part) in [(&sheets[..3], 1.0 - round), (&sheets[1..], round)] {
        if part <= 0.0 {
            continue;
        }
        for i in 1..=GLOW_LAYERS {
            let out = i as f64 / GLOW_LAYERS as f64;
            let strength = GLOW_STRENGTH * (1.0 - out + 1.0 / GLOW_LAYERS as f64).powf(1.5);
            cr.set_source_rgba(0.0, 0.0, 0.0, strength * level * part);
            cr.set_line_width(2.0 * GLOW * out);
            three.iter().for_each(|(sheet, _)| trace(cr, sheet));
            cr.stroke()?;
        }
    }
    for (sheet, there) in sheets.iter().filter(|(_, there)| *there > 0.0) {
        cr.set_source_rgba(0.0, 0.0, 0.0, there * (gray_alpha + (1.0 - gray_alpha) * level));
        trace(cr, sheet);
        cr.fill()?;
    }
    let shape = cr.pop_group()?;
    // Each point goes from the gray to its own color. One picture fading out
    // under another would dim halfway.
    cr.push_group();
    cr.set_source_rgb(r, g, b);
    cr.paint()?;
    paint_mesh(cr, angle, level)?;
    cr.pop_group_to_source()?;
    cr.mask(&shape)
}

/// The sheets when a round has come so far, and how much of each is there:
/// the one that goes out of sight, two that move back a place, and the new
/// first one. That opens in the room the one before it leaves, always the
/// same gap from it, so that none lies over another.
fn sheets_at(round: f64) -> [(Sheet, f64); 4] {
    let ease = |t: f64| {
        let t = t.clamp(0.0, 1.0);
        t * t * (3.0 - 2.0 * t)
    };
    let mix = |a: f64, b: f64, t: f64| a + (b - a) * t;
    let between = |a: &Sheet, b: &Sheet| -> Sheet { std::array::from_fn(|i| mix(a[i], b[i], round)) };
    let [last, middle, first] = &SHEETS;
    let back = between(first, middle);
    let top = back[1] + back[3] + GAP;
    let bottom = first[1] + first[3] + mix(BELOW, 0.0, ease(round));
    let wide = mix(middle[2], first[2], 1.0 - (1.0 - round).powi(2));
    let high = (bottom - top).max(0.0);
    let new = [f64::from(SIZE) / 2.0 - wide / 2.0, top, wide, high, mix(0.6, first[4], round).min(high / 2.0)];
    [(between(last, &GONE), 1.0 - ease(round)), (between(middle, last), 1.0), (back, 1.0), (new, ease(round / 0.35))]
}

fn trace(cr: &cairo::Context, &[x, y, w, h, r]: &Sheet) {
    use std::f64::consts::{FRAC_PI_2, PI};
    cr.new_sub_path();
    cr.arc(x + w - r, y + r, r, -FRAC_PI_2, 0.0);
    cr.arc(x + w - r, y + h - r, r, 0.0, FRAC_PI_2);
    cr.arc(x + r, y + h - r, r, FRAC_PI_2, PI);
    cr.arc(x + r, y + r, r, PI, PI + FRAC_PI_2);
    cr.close_path();
}

/// The mesh over the icon and the room around it, one color per point of
/// the drawing, over what is there by `level`: it is smooth enough to be stretched on a sharper screen.
fn paint_mesh(cr: &cairo::Context, angle: f64, level: f64) -> Result<(), cairo::Error> {
    const SIDE: i32 = SIZE + 2 * MARGIN;
    let half = f64::from(SIZE) / 2.0;
    let points = mesh_at(angle);
    let place = |i: i32| (f64::from(i - MARGIN) + 0.5 - half) / half;
    let mut pixels = Vec::with_capacity((SIDE * SIDE * 4) as usize);
    for y in 0..SIDE {
        for x in 0..SIDE {
            let (r, g, b) = color_at(&points, place(x), place(y));
            let part = |c: f64| (c * 255.0).round() as u32;
            pixels.extend_from_slice(&(part(r) << 16 | part(g) << 8 | part(b)).to_ne_bytes());
        }
    }
    let picture = cairo::ImageSurface::create_for_data(pixels, cairo::Format::Rgb24, SIDE, SIDE, SIDE * 4)?;
    cr.set_source_surface(&picture, -f64::from(MARGIN), -f64::from(MARGIN))?;
    cr.source().set_extend(cairo::Extend::Pad);
    cr.paint_with_alpha(level)
}

/// Where the mesh's points are once the turn has come to `angle`. Each goes
/// its own way, in whole rounds, so that the turn has no seam.
fn mesh_at(angle: f64) -> [(f64, f64); MESH.len()] {
    std::array::from_fn(|i| {
        let (home, own) = (MESH[i].1, i as f64 * 2.4);
        let way = if i % 2 == 0 { 1.0 } else { -1.0 };
        (home.0 + WANDER * (way * angle + own).cos(), home.1 + WANDER * (way * angle + own * 1.7).sin())
    })
}

/// The mesh's color at a place: that of every point, the nearer the more.
fn color_at(points: &[(f64, f64); MESH.len()], x: f64, y: f64) -> Color {
    let (mut sum, mut all) = ((0.0, 0.0, 0.0), 0.0);
    for (&(px, py), ((r, g, b), _)) in points.iter().zip(MESH) {
        let weight = ((x - px).powi(2) + (y - py).powi(2) + 0.08).powi(-2);
        // Blended as light is, or the colors darken where they meet.
        sum = (sum.0 + r * r * weight, sum.1 + g * g * weight, sum.2 + b * b * weight);
        all += weight;
    }
    ((sum.0 / all).sqrt(), (sum.1 / all).sqrt(), (sum.2 / all).sqrt())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_round_of_the_sheets_ends_where_it_began() {
        let near = |a: &Sheet, b: &Sheet| a.iter().zip(b).all(|(a, b)| (a - b).abs() < 1e-9);
        let (from, to) = (sheets_at(0.0), sheets_at(1.0));
        for (n, sheet) in SHEETS.iter().enumerate() {
            assert!(near(&from[n].0, sheet) && near(&to[n + 1].0, sheet), "{n}");
            assert!(from[n].1 == 1.0 && to[n + 1].1 == 1.0, "{n}");
        }
        assert!(from[3].1 == 0.0 && to[0].1 == 0.0);
    }

    #[test]
    fn no_sheet_lies_over_another_or_jumps() {
        let mut was = sheets_at(0.0);
        for i in 1..=100 {
            let now = sheets_at(f64::from(i) / 100.0);
            for two in now.windows(2) {
                assert!(two[0].0[1] + two[0].0[3] < two[1].0[1] - 0.9, "{i}: {two:?}");
            }
            for ((a, there), (b, then)) in was.iter().zip(&now) {
                assert!(a.iter().zip(b).all(|(a, b)| (a - b).abs() < 0.2) && (there - then).abs() < 0.05, "{i}");
            }
            was = now;
        }
    }

    #[test]
    fn a_turn_of_the_mesh_ends_where_it_began() {
        for (a, b) in mesh_at(0.0).iter().zip(mesh_at(std::f64::consts::TAU)) {
            assert!((a.0 - b.0).abs() < 1e-9 && (a.1 - b.1).abs() < 1e-9);
        }
    }

    #[test]
    fn a_point_of_the_mesh_shows_its_own_color() {
        // Alone in its corner, far from the others.
        let mut points = [(50.0, 50.0); MESH.len()];
        points[0] = (0.0, 0.0);
        let (got, own) = (color_at(&points, 0.0, 0.0), MESH[0].0);
        assert!((got.0 - own.0).abs() < 0.01 && (got.1 - own.1).abs() < 0.01 && (got.2 - own.2).abs() < 0.01);
    }
}
