//! The switch under the cubes between light and dark sheets: a ball in a
//! tray, a sun at one end and a moon at the other, which it turns into as it
//! rolls there. It answers the pointer as the arrows do.

use std::cell::{Cell, RefCell};
use std::f32::consts::{FRAC_PI_2, PI, TAU};
use std::rc::Rc;

use gtk::glib;
use gtk::prelude::*;

use crate::i18n::i18n;

use super::arrows::{after, seen, turn_y, Matrix};
use super::draw::Lay;
use super::film::to;
use super::sway::{Rest, Stance, Sway, Swing};
use super::{HoloEvent, HoloStage, State};

/// The tray, two units long as the arrow is: half its height, which is also
/// how round its ends are, and half its straight sides.
const ROUND: f32 = 0.44;
const HALF: f32 = 0.52;
/// Its rim and its floor, and how round the edge outside, the lip inside
/// and the way down to the floor are.
const TOP: f32 = 0.14;
const FLOOR: f32 = -0.05;
const EDGE: f32 = 0.05;
const LIP: f32 = 0.035;
const HOLLOW: f32 = 0.09;
/// How wide the rim is, lip and edge included.
const RIM: f32 = 0.12;
/// The ball. Half a turn takes it from one end to the other.
const BALL: f32 = 2.0 * HALF / PI;
/// How far it leaves the floor on its way.
const HOP: f32 = 0.10;
/// The steps round an end, along a side, over a curve and in to the middle.
const ENDS: usize = 24;
const SIDES: usize = 10;
const CURVE: usize = 5;
const RINGS: usize = 5;

/// The tray lies less flat than the arrows, or its ball would hide it.
pub(super) const LYING: Rest = Rest { turned: false, lying: -0.80, raised: -0.52 };

/// The tray: vertices (position, normal) and the order to draw them in.
pub(super) fn tray() -> (Vec<f32>, Vec<u16>) {
    // Its outline, and the way out from it.
    let mut rim: Vec<((f32, f32), (f32, f32))> = Vec::new();
    for (side, from) in [(1.0_f32, -FRAC_PI_2), (-1.0, FRAC_PI_2)] {
        for k in 0..=ENDS {
            let (s, c) = (from + PI * k as f32 / ENDS as f32).sin_cos();
            rim.push(((side * HALF + ROUND * c, ROUND * s), (c, s)));
        }
        for k in 1..SIDES {
            let x = side * HALF * (1.0 - 2.0 * k as f32 / SIDES as f32);
            rim.push(((x, side * ROUND), (0.0, side)));
        }
    }
    // Rings from the foot outside over the rim to the floor: how far in,
    // how high, and the normal's part outward and up.
    let mut rings = vec![(0.0, -TOP, 1.0, 0.0)];
    let mut curve = |middle: (f32, f32), radius: f32, from: f32, by: f32, hollow: f32| {
        for k in 0..=CURVE {
            let (s, c) = (from + by * k as f32 / CURVE as f32).sin_cos();
            rings.push((middle.0 - radius * c * hollow, middle.1 + radius * s * hollow, c, s));
        }
    };
    curve((EDGE, TOP - EDGE), EDGE, 0.0, FRAC_PI_2, 1.0);
    curve((RIM - LIP, TOP - LIP), LIP, FRAC_PI_2, FRAC_PI_2, 1.0);
    curve((RIM + HOLLOW, FLOOR + HOLLOW), HOLLOW, PI, -FRAC_PI_2, -1.0);
    let n = rim.len();
    let mut points: Vec<f32> = Vec::new();
    for (inset, z, out, up) in &rings {
        for (at, way) in &rim {
            points.extend([at.0 - way.0 * inset, at.1 - way.1 * inset, *z, way.0 * out, way.1 * out, *up]);
        }
    }
    // The floor, in to the line between the two ends.
    let last = rings.len() - 1;
    for ring in 1..=RINGS {
        let t = ring as f32 / RINGS as f32;
        for i in 0..n {
            let edge = (points[6 * (last * n + i)], points[6 * (last * n + i) + 1]);
            let line = edge.0.clamp(-HALF, HALF);
            points.extend([edge.0 + (line - edge.0) * t, edge.1 * (1.0 - t), FLOOR, 0.0, 0.0, 1.0]);
        }
    }
    let mut order = Vec::new();
    for ring in 0..last + RINGS {
        for i in 0..n {
            let at = |ring: usize, i: usize| (ring * n + i % n) as u16;
            let (a, b, c, d) = (at(ring, i), at(ring, i + 1), at(ring + 1, i), at(ring + 1, i + 1));
            order.extend([a, b, c, c, b, d]);
        }
    }
    (points, order)
}

/// A ball of radius 1.
pub(super) fn ball() -> (Vec<f32>, Vec<u16>) {
    const ROUNDS: usize = 40;
    const ROWS: usize = 24;
    let (mut points, mut order) = (Vec::new(), Vec::new());
    for row in 0..=ROWS {
        let (up, level) = (PI * row as f32 / ROWS as f32).sin_cos();
        for k in 0..=ROUNDS {
            let (s, c) = (TAU * k as f32 / ROUNDS as f32).sin_cos();
            let at = [up * c, up * s, level];
            points.extend(at);
            points.extend(at);
            if row < ROWS && k < ROUNDS {
                let a = (row * (ROUNDS + 1) + k) as u16;
                let b = a + ROUNDS as u16 + 1;
                order.extend([a, b, a + 1, a + 1, b, b + 1]);
            }
        }
    }
    (points, order)
}

pub(super) struct Lamp {
    pub(super) button: gtk::Button,
    sway: RefCell<Sway>,
    /// The sheets are dark, and how far the ball has come: 0 the sun's end,
    /// 1 the moon's.
    dark: Cell<bool>,
    way: RefCell<Swing>,
    /// How dark it is by now, for the light the ball gives.
    dusk: Cell<f32>,
}

/// The switch as it stands.
#[derive(Clone, Copy, Debug)]
pub(super) struct LampLook {
    pub(super) stance: Stance,
    pub(super) ball: Matrix,
    pub(super) ball_turn: Matrix,
    pub(super) dusk: f32,
}

impl Lamp {
    pub(super) fn new(button: gtk::Button) -> Self {
        let this = Self {
            button,
            sway: RefCell::default(),
            dark: Cell::new(false),
            way: RefCell::default(),
            dusk: Cell::new(0.0),
        };
        this.tell();
        this
    }

    /// What a click does.
    pub(super) fn name(&self) -> String {
        if self.dark.get() { i18n("Switch to light") } else { i18n("Switch to dark") }
    }

    fn tell(&self) {
        self.button.update_property(&[gtk::accessible::Property::Label(&self.name())]);
    }

    /// Stand as the sheets are, on the way there or `at_once`.
    pub(super) fn set(&self, dark: bool, at_once: bool) {
        self.dark.set(dark);
        self.tell();
        if at_once {
            let end = f32::from(u8::from(dark));
            *self.way.borrow_mut() = Swing { at: end, speed: 0.0 };
            self.dusk.set(end);
        }
    }

    pub(super) fn look(&self) -> LampLook {
        let stance = self.sway.borrow().stance(&LYING);
        // It bumps against the ends rather than going over them.
        let way = self.way.borrow().at.clamp(-0.02, 1.02);
        let x = HALF * (2.0 * way - 1.0);
        let z = FLOOR + BALL + HOP * (PI * way.clamp(0.0, 1.0)).sin() + 0.35 * stance.poke[2].max(0.0);
        let roll = turn_y(PI * way);
        let mut own = roll;
        for v in &mut own[..12] {
            *v *= BALL;
        }
        (own[12], own[14]) = (x, z);
        let size = stance.size;
        LampLook {
            stance,
            ball: seen(&after(&stance.turn, &own), size),
            ball_turn: after(&stance.turn, &roll),
            dusk: self.dusk.get(),
        }
    }
}

impl HoloStage {
    /// Before the mode comes on: whether its sheets will be dark.
    pub(crate) fn light_lamp(&self, dark: bool) {
        self.0.lamp.set(dark, true);
    }

    pub(super) fn wire_lamp(&self) {
        let button = &self.0.lamp.button;
        self.follow(button, |this, at| this.0.lamp.sway.borrow_mut().point(at));
        let weak = Rc::downgrade(&self.0);
        button.connect_clicked(move |_| {
            let Some(inner) = weak.upgrade().filter(|i| i.state.get() == State::On) else { return };
            let this = HoloStage(inner);
            let dark = !this.0.lamp.dark.get();
            this.0.lamp.sway.borrow_mut().ripple();
            this.0.lamp.set(dark, false);
            // The reader's bars would turn a frame before its message: its
            // picture stands in until all of it has.
            let front = this.0.scene.borrow().front();
            if let Some(key) = front {
                this.keep_face(key, false, Lay::Now);
            }
            this.hide_face();
            this.emit(HoloEvent::Dark(dark));
            this.wake();
        });
        let weak = Rc::downgrade(&self.0);
        let id = adw::StyleManager::default().connect_dark_notify(move |_| {
            // The theme's colors are looked up anew only after this.
            let weak = weak.clone();
            glib::idle_add_local_once(move || {
                if let Some(inner) = weak.upgrade().filter(|i| i.state.get() == State::On) {
                    // The desktop can turn it as well as the switch.
                    inner.lamp.set(adw::StyleManager::default().is_dark(), false);
                    HoloStage(inner).recolor();
                }
            });
        });
        let id = Cell::new(Some(id));
        self.0.stage.connect_destroy(move |_| {
            if let Some(id) = id.take() {
                adw::StyleManager::default().disconnect(id);
            }
        });
    }

    /// The switch's part of a frame of the clock.
    pub(super) fn tick_lamp(&self, ms: f32) -> bool {
        let lamp = &self.0.lamp;
        let still = self.still_life();
        let on = self.0.state.get() == State::On;
        let flags = lamp.button.state_flags();
        let over = on && lamp.button.can_target() && flags.contains(gtk::StateFlags::PRELIGHT);
        let pressed = flags.contains(gtk::StateFlags::ACTIVE);
        let mut draw = lamp.sway.borrow_mut().step(ms, &LYING, over, pressed, still);
        let end = f32::from(u8::from(lamp.dark.get()));
        draw |= lamp.way.borrow_mut().step_by((95.0, 14.0), end, (ms / 1000.0).min(0.05), still);
        draw | to(&lamp.dusk, end, if still { 1.0 } else { ms / 420.0 })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_tray_and_the_ball_are_whole() {
        for (points, order) in [tray(), ball()] {
            let n = (points.len() / 6) as u16;
            assert!(order.iter().all(|i| *i < n));
            assert!(order.len() % 3 == 0 && points.len() % 6 == 0);
            for v in points.chunks(6) {
                let len = (v[3] * v[3] + v[4] * v[4] + v[5] * v[5]).sqrt();
                assert!((len - 1.0).abs() < 1e-3);
            }
        }
    }

    /// From one end to the other the ball stays over the tray, clear of its
    /// rim, and shows the other half once there.
    #[test]
    fn the_ball_rolls_between_the_rims() {
        let across = (BALL * BALL - (TOP - FLOOR - BALL).powi(2)).sqrt();
        assert!(across < ROUND - RIM, "{across}");
        let half = turn_y(PI);
        assert!((half[10] + 1.0).abs() < 1e-5);
    }
}
