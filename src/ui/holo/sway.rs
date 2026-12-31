//! How an arrow answers the pointer: it comes up on a spring and leans away
//! under it, and its body is soft, swelling to meet the pointer and carrying
//! slow waves away from it. The cubes hang on the same springs.

use std::rc::Rc;

use gtk::prelude::*;

use crate::i18n::i18n;

use super::arrows::{after, on_face, seen, turn_x, turn_y, Matrix};
use super::camera::smooth;
use super::listing::views;
use super::scene::toward;
use super::{HoloStage, State};

/// The springs: how stiff, and how soon they calm down. They swing past.
const STIFF: f32 = 170.0;
const CALM: f32 = 11.0;
/// How something lies on the floor: turned round, and how far back at rest
/// and under the pointer, in radians.
pub(super) struct Rest {
    pub(super) turned: bool,
    pub(super) lying: f32,
    pub(super) raised: f32,
}
pub(super) const DEEPER: Rest = Rest { turned: false, lying: -0.98, raised: -0.64 };
pub(super) const NEARER: Rest = Rest { turned: true, ..DEEPER };
/// How far the body swells under the pointer, gives way to a push, and
/// waves: under the pointer, and once pressed.
const SWELL: f32 = 0.10;
const DENT: f32 = 0.20;
const WAVE: f32 = 0.016;
const RIPPLE: f32 = 0.055;

/// Something on a spring.
#[derive(Clone, Copy, Debug, Default)]
pub(super) struct Swing {
    pub(super) at: f32,
    pub(super) speed: f32,
}

impl Swing {
    /// Toward `target`, or right there with `still`. Says whether it moved.
    pub(super) fn step(&mut self, target: f32, secs: f32, still: bool) -> bool {
        self.step_by((STIFF, CALM), target, secs, still)
    }

    /// On a spring that stiff and that calm.
    pub(super) fn step_by(&mut self, (stiff, calm): (f32, f32), target: f32, secs: f32, still: bool) -> bool {
        if still {
            self.speed = 0.0;
            return std::mem::replace(&mut self.at, target) != target;
        }
        // In short steps, or a slow frame would throw it off.
        let steps = (secs / 0.004).ceil().max(1.0);
        let dt = secs / steps;
        for _ in 0..steps as usize {
            self.speed += (stiff * (target - self.at) - calm * self.speed) * dt;
            self.at += self.speed * dt;
        }
        if (self.at - target).abs() < 0.0005 && self.speed.abs() < 0.004 {
            let was = std::mem::replace(self, Self { at: target, speed: 0.0 });
            return was.at != target;
        }
        true
    }
}

#[derive(Default)]
pub(super) struct Sway {
    /// The pointer on the button, from -1 to 1 each way and up.
    at: Option<(f32, f32)>,
    /// How much of the pointer, and of a push, is there.
    level: f32,
    pressed: f32,
    /// How far it has gone out, with nothing where it leads.
    out: f32,
    up: Swing,
    lean: [Swing; 2],
    /// The place on the arrow's face the pointer pulls at, and how far that
    /// has come up.
    place: [Swing; 2],
    swell: Swing,
    /// What is left of the last press, and how far the waves have run.
    ripple: f32,
    phase: f32,
}

/// An arrow as it is held.
#[derive(Clone, Copy, Debug)]
pub(super) struct Stance {
    pub(super) turn: Matrix,
    pub(super) matrix: Matrix,
    /// How much larger than at rest it shows.
    pub(super) size: f32,
    /// The place it swells at, how far, and how high its waves are.
    pub(super) poke: [f32; 4],
    pub(super) phase: f32,
    pub(super) level: f32,
    pub(super) pressed: f32,
}

fn half_turn(turned: bool) -> Matrix {
    let round = if turned { -1.0 } else { 1.0 };
    [
        round, 0.0, 0.0, 0.0, 0.0, round, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0,
    ]
}

impl Sway {
    /// One frame. With `still` it follows the pointer without swinging.
    pub(super) fn step(&mut self, ms: f32, rest: &Rest, usable: bool, pressed: bool, still: bool) -> bool {
        let at = self.at.filter(|_| usable);
        let one = |on: bool| f32::from(u8::from(on));
        let fresh = self.level == 0.0 && at.is_some();
        let mut changed = toward(&mut self.level, one(at.is_some()), ms / 190.0);
        changed |= toward(&mut self.pressed, one(pressed), ms / 80.0);
        let secs = (ms / 1000.0).min(0.05);
        let level = self.level();
        changed |= self.up.step(level, secs, still);
        // Gone, it leaves the arrow to straighten up.
        let (x, y) = at.unwrap_or_default();
        changed |= self.lean[0].step(x, secs, still);
        changed |= self.lean[1].step(y, secs, still);
        if let Some(at) = at {
            let on = on_face(&after(&turn_x(rest.raised), &half_turn(rest.turned)), at);
            for (place, to) in self.place.iter_mut().zip([on.0, on.1]) {
                // Where the pointer came on, not from where it left.
                changed |= place.step(to.clamp(-1.0, 1.0), secs, still || fresh);
            }
        }
        changed |= self.swell.step(SWELL * level - DENT * self.pressed, secs, still);
        self.ripple = if still || self.ripple < 0.004 { 0.0 } else { self.ripple * (-3.2 * secs).exp() };
        self.phase = (self.phase + secs * (2.6 + 7.0 * self.ripple)) % std::f32::consts::TAU;
        if still {
            return changed;
        }
        changed || level > 0.0 || self.ripple > 0.0
    }

    /// Light up if it leads anywhere, or go out.
    fn lead(&mut self, somewhere: bool, ms: f32, still: bool) -> bool {
        toward(&mut self.out, f32::from(u8::from(!somewhere)), if still { 1.0 } else { ms / 220.0 })
    }

    pub(super) fn usable(&self) -> f32 {
        1.0 - smooth(0.0, 1.0, self.out)
    }

    pub(super) fn point(&mut self, at: Option<(f32, f32)>) {
        self.at = at;
    }

    fn level(&self) -> f32 {
        smooth(0.0, 1.0, self.level)
    }

    /// The button was pressed: a push that runs out from the pointer.
    pub(super) fn ripple(&mut self) {
        self.ripple = 1.0;
        self.up.speed += 2.4;
    }

    pub(super) fn stance(&self, rest: &Rest) -> Stance {
        let up = self.up.at.clamp(-0.4, 1.4);
        let [x, y] = self.lean.map(|l| l.at.clamp(-1.3, 1.3));
        let pitch = rest.lying + (rest.raised - rest.lying) * up - 0.08 * self.pressed - 0.15 * y;
        let turn = after(&after(&turn_x(pitch), &turn_y(0.22 * x)), &half_turn(rest.turned));
        let size = 1.0 + 0.05 * up - 0.05 * self.pressed;
        Stance {
            turn,
            matrix: seen(&turn, size),
            size,
            poke: [
                self.place[0].at,
                self.place[1].at,
                self.swell.at.clamp(-0.24, 0.20),
                WAVE * self.level() + RIPPLE * self.ripple,
            ],
            phase: self.phase,
            level: self.level(),
            pressed: self.pressed,
        }
    }
}

impl HoloStage {
    /// Tell `then` where on `button` the pointer is, from -1 to 1 each way
    /// and up, and once it has gone.
    pub(super) fn follow(&self, button: &gtk::Button, then: impl Fn(&HoloStage, Option<(f32, f32)>) + 'static) {
        let motion = gtk::EventControllerMotion::new();
        let then = Rc::new(then);
        let weak = Rc::downgrade(&self.0);
        let tell = move |motion: &gtk::EventControllerMotion, at: Option<(f64, f64)>| {
            let (Some(inner), Some(on)) = (weak.upgrade(), motion.widget()) else { return };
            let part = |at: f64, of: i32| (at / f64::from(of.max(1)) * 2.0 - 1.0).clamp(-1.0, 1.0) as f32;
            let this = HoloStage(inner);
            then(&this, at.map(|(x, y)| (part(x, on.width()), -part(y, on.height()))));
            this.wake();
        };
        let (enter, over) = (tell.clone(), tell.clone());
        motion.connect_enter(move |m, x, y| enter(m, Some((x, y))));
        motion.connect_motion(move |m, x, y| over(m, Some((x, y))));
        motion.connect_leave(move |m| tell(m, None));
        button.add_controller(motion);
    }

    pub(super) fn wire_arrows(&self) {
        for (i, button) in [&self.0.deeper, &self.0.nearer].into_iter().enumerate() {
            self.follow(button, move |this, at| this.0.sways.borrow_mut()[i].point(at));
            let weak = Rc::downgrade(&self.0);
            button.connect_clicked(move |_| {
                if let Some(inner) = weak.upgrade() {
                    inner.sways.borrow_mut()[i].ripple();
                    HoloStage(inner).wake();
                }
            });
        }
    }

    /// What the control under the pointer does, told beside it: a tooltip
    /// would lie over it.
    pub(super) fn tick_hint(&self) {
        let inner = &self.0;
        let on = inner.state.get() == State::On;
        // Not while they go from where they were to where they will be.
        let (flying, listing) = (inner.wall.borrow().flying(), self.list_flying() || inner.beside.flying());
        let buttons = inner.controls_there();
        let over = buttons.iter().position(|b| {
            on && b.is_sensitive() && b.can_target() && b.state_flags().contains(gtk::StateFlags::PRELIGHT)
        });
        let hint = &inner.browse.hint;
        let Some(over) = over.filter(|i| !flying && !(listing && *i >= 2)) else {
            hint.remove_css_class("shown");
            return;
        };
        let says = match over {
            0 | 1 => self.way_name(self.ways()[over]),
            2 => self.list_name(),
            3 | 4 => views()[over - 2].clone(),
            5 => inner.lamp.name(),
            _ => i18n("Show only the scene"),
        };
        if inner.browse.hinted.replace(over) != over || hint.label() != says {
            hint.set_label(&says);
            inner.stage.queue_allocate();
        }
        hint.add_css_class("shown");
    }

    /// The arrows' part of a frame of the clock.
    pub(super) fn tick_arrows(&self, ms: f32) -> bool {
        let inner = &self.0;
        let still = self.still_life();
        let on = inner.state.get() == State::On;
        let mut draw = false;
        let leads = self.leads();
        for (i, (button, rest)) in [(&inner.deeper, DEEPER), (&inner.nearer, NEARER)].into_iter().enumerate() {
            let flags = button.state_flags();
            let usable = on && button.is_sensitive() && flags.contains(gtk::StateFlags::PRELIGHT);
            let pressed = flags.contains(gtk::StateFlags::ACTIVE);
            let sway = &mut inner.sways.borrow_mut()[i];
            draw |= sway.lead(leads[i], ms, still) | sway.step(ms, &rest, usable, pressed, still);
        }
        draw
    }
}

#[cfg(test)]
mod tests {
    use super::super::arrows::solid;
    use super::*;

    /// As in arrow.vert.
    fn swollen(s: &Stance, v: &[f32]) -> [f32; 3] {
        let [x, y, height, wave] = s.poke;
        let r = ((v[0] - x).powi(2) + (v[1] - y).powi(2) + 0.04).sqrt();
        let z = height * (-r * r * 3.2).exp() + wave * (6.0 * r - s.phase).sin() * (-1.1 * r).exp();
        [v[0], v[1], v[2] + z]
    }

    /// Every corner lands inside its picture, however it is poked.
    #[test]
    fn the_arrow_fits_its_picture() {
        let (points, _) = solid();
        for rest in [DEEPER, NEARER, super::super::lamp::LYING] {
            for at in [None, Some((0.0, 0.0)), Some((-1.0, 1.0)), Some((1.0, -1.0)), Some((1.0, 1.0)), Some((0.0, 1.0))] {
                let mut sway = Sway { at, ..Default::default() };
                for frame in 0..90 {
                    if frame == 40 {
                        sway.ripple();
                    }
                    sway.step(16.0, &rest, true, frame > 60, false);
                    let s = sway.stance(&rest);
                    for v in points.chunks(6) {
                        let [x, y, z] = swollen(&s, v);
                        let to = |row: usize| s.matrix[row] * x + s.matrix[4 + row] * y + s.matrix[8 + row] * z + s.matrix[12 + row];
                        let w = to(3);
                        assert!(w > 0.0 && (to(0) / w).abs() < 1.0 && (to(1) / w).abs() < 1.0, "{at:?} frame {frame}");
                    }
                }
            }
        }
    }

    /// It swings past where it ends up, and is flat and still again once the
    /// pointer has gone.
    #[test]
    fn it_answers_the_pointer_and_comes_to_rest() {
        let mut sway = Sway { at: Some((0.4, 0.2)), ..Default::default() };
        let mut most = 0.0_f32;
        for _ in 0..90 {
            assert!(sway.step(16.0, &DEEPER, true, false, false));
            most = most.max(sway.up.at);
        }
        assert!(most > 1.02);
        assert!((sway.stance(&DEEPER).poke[2] - SWELL).abs() < 0.01);
        sway.at = None;
        let mut frames = 0;
        while sway.step(16.0, &DEEPER, true, false, false) {
            frames += 1;
            assert!(frames < 400);
        }
        let s = sway.stance(&DEEPER);
        assert_eq!((s.poke[2], s.poke[3], s.level), (0.0, 0.0, 0.0));
    }

    /// Without animations it follows the pointer and stands.
    #[test]
    fn it_does_not_swing_with_animations_off() {
        let mut sway = Sway { at: Some((0.4, 0.2)), ..Default::default() };
        let frames = (0..90).filter(|_| sway.step(16.0, &DEEPER, true, false, true)).count();
        assert!(frames < 20);
    }

    /// What the pointer pulls at is what it points at.
    #[test]
    fn the_place_on_the_face_is_under_the_pointer() {
        for turned in [false, true] {
            let turn = after(&turn_x(DEEPER.raised), &half_turn(turned));
            let m = seen(&turn, 1.0);
            for at in [(0.0, 0.0), (0.4, -0.3), (-0.5, 0.5)] {
                let (x, y) = on_face(&turn, at);
                let z = solid().0[2];
                let to = |row: usize| m[row] * x + m[4 + row] * y + m[8 + row] * z + m[12 + row];
                assert!((to(0) / to(3) - at.0).abs() < 1e-3 && (to(1) / to(3) - at.1).abs() < 1e-3);
            }
        }
    }
}
