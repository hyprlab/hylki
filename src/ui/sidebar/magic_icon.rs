//! Magic Focus Mode's icon in the account rail: a stack of sheets, gray like
//! the icons beside it. Under the pointer it takes on a rainbow that turns
//! slowly, with a little of its light around it, eased in and out as the
//! unified button's ring is (see `unified_ring`).

use gtk::cairo;
use gtk::prelude::*;

use super::unified_ring::{follow_hover, Motion};

const SIZE: i32 = 16;
/// How far the light reaches past the sheets, and the faint layers it is
/// made of.
const GLOW: f64 = 3.5;
const GLOW_LAYERS: usize = 7;
const GLOW_STRENGTH: f64 = 0.13;
/// The room around the icon the light is drawn in.
const MARGIN: i32 = 5;
/// Slower than the ring: this one is a rainbow all the way round.
const TURN_SECS: f64 = 7.0;
/// `.folder-icon`'s opacity, which the icons beside it have.
const GRAY: f64 = 0.75;

const RAINBOW: [(f64, f64, f64); 6] = [
    (1.00, 0.31, 0.43),
    (1.00, 0.60, 0.18),
    (0.95, 0.78, 0.12),
    (0.20, 0.79, 0.44),
    (0.18, 0.62, 1.00),
    (0.65, 0.36, 0.96),
];

/// The sheets, back to front: x, y, width, height, corner radius.
const SHEETS: [(f64, f64, f64, f64, f64); 3] =
    [(5.0, 1.0, 6.0, 1.5, 0.75), (3.125, 3.75, 9.75, 1.75, 0.875), (1.0, 7.0, 14.0, 8.0, 2.0)];

thread_local! {
    static MOTION: Motion = Motion::new(TURN_SECS);
}

/// The icon, which lights up while the pointer is on `over`.
pub(super) fn magic_icon(over: &impl IsA<gtk::Widget>) -> gtk::Widget {
    let place = gtk::Box::new(gtk::Orientation::Horizontal, 0);
    place.set_size_request(SIZE, SIZE);
    let drawing = gtk::DrawingArea::new();
    drawing.set_can_target(false);
    drawing.set_draw_func(|area, cr, _, _| {
        let (angle, level) = MOTION.with(|m| (m.angle(), m.eased()));
        // A picture that cannot be drawn is no icon, and no more than that.
        let _ = draw(cr, &area.color(), angle, level);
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
    follow_hover(&MOTION, over, &drawing);
    overlay.upcast()
}

fn draw(cr: &cairo::Context, gray: &gtk::gdk::RGBA, angle: f64, level: f64) -> Result<(), cairo::Error> {
    cr.translate(f64::from(MARGIN), f64::from(MARGIN));
    let part = |c: f32| f64::from(c);
    cr.set_source_rgba(part(gray.red()), part(gray.green()), part(gray.blue()), part(gray.alpha()) * GRAY * (1.0 - level));
    trace(cr);
    cr.fill()?;
    if level <= 0.0 {
        return Ok(());
    }
    // The rainbow shows through the sheets, and faintly through the lines
    // drawn wider and wider around them.
    cr.push_group();
    cr.set_line_join(cairo::LineJoin::Round);
    for i in 1..=GLOW_LAYERS {
        cr.set_source_rgba(0.0, 0.0, 0.0, GLOW_STRENGTH * level);
        cr.set_line_width(2.0 * GLOW * i as f64 / GLOW_LAYERS as f64);
        trace(cr);
        cr.stroke()?;
    }
    cr.set_source_rgba(0.0, 0.0, 0.0, level);
    trace(cr);
    cr.fill()?;
    let shape = cr.pop_group()?;
    cr.push_group();
    rainbow(cr, angle)?;
    cr.pop_group_to_source()?;
    cr.mask(&shape)
}

fn trace(cr: &cairo::Context) {
    use std::f64::consts::{FRAC_PI_2, PI};
    for (x, y, w, h, r) in SHEETS {
        cr.new_sub_path();
        cr.arc(x + w - r, y + r, r, -FRAC_PI_2, 0.0);
        cr.arc(x + w - r, y + h - r, r, 0.0, FRAC_PI_2);
        cr.arc(x + r, y + h - r, r, FRAC_PI_2, PI);
        cr.arc(x + r, y + r, r, PI, PI + FRAC_PI_2);
        cr.close_path();
    }
}

/// The colors around the icon's middle, each running into the next, turned
/// by `angle`.
fn rainbow(cr: &cairo::Context, angle: f64) -> Result<(), cairo::Error> {
    use std::f64::consts::TAU;
    const STEPS: usize = 96;
    let middle = f64::from(SIZE) / 2.0;
    // Wedges that meet without a seam.
    cr.set_antialias(cairo::Antialias::None);
    for i in 0..STEPS {
        let (r, g, b) = color_at(i as f64 / STEPS as f64);
        cr.set_source_rgb(r, g, b);
        let from = angle + TAU * i as f64 / STEPS as f64;
        cr.move_to(middle, middle);
        cr.arc(middle, middle, f64::from(SIZE + MARGIN), from, from + 1.5 * TAU / STEPS as f64);
        cr.close_path();
        cr.fill()?;
    }
    Ok(())
}

/// The rainbow's color at `t`, 0 to 1 once around.
fn color_at(t: f64) -> (f64, f64, f64) {
    let at = t.rem_euclid(1.0) * RAINBOW.len() as f64;
    let (a, b) = (RAINBOW[at as usize % RAINBOW.len()], RAINBOW[(at as usize + 1) % RAINBOW.len()]);
    let mix = |x: f64, y: f64| x + (y - x) * at.fract();
    (mix(a.0, b.0), mix(a.1, b.1), mix(a.2, b.2))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_rainbow_closes_on_itself() {
        assert_eq!(color_at(0.0), RAINBOW[0]);
        assert_eq!(color_at(1.0), RAINBOW[0]);
        let (near, end) = (color_at(0.9999), RAINBOW[0]);
        assert!((near.0 - end.0).abs() < 0.01 && (near.1 - end.1).abs() < 0.01 && (near.2 - end.2).abs() < 0.01);
    }
}
