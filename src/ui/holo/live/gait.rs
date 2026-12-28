//! What the birds that go about on the snow have in common: how a muscle
//! takes something where it is wanted, how a foot is set down, and how all of
//! that is kept for a stay. stroll.rs has how a dove walks, hopper.rs how a
//! cardinal hops.

use std::f32::consts::{PI, TAU};
use std::sync::Arc;

use super::joints::{AT, HOLDS};
use super::shape::step;

/// How long one moment is that they are worked out by.
pub(super) const D: f32 = 1.0 / 120.0;

/// One of N numbers for every moment of a stay.
#[derive(Clone)]
pub(super) struct Track<const N: usize> {
    pub(super) rate: f32,
    pub(super) all: Vec<[f32; N]>,
}

impl<const N: usize> Track<N> {
    /// Between two moments, as smooth as through all of them.
    pub(super) fn at(&self, secs: f32) -> [f32; N] {
        let last = self.all.len() as i32 - 1;
        let t = (secs * self.rate).clamp(0.0, last as f32);
        let (i, f) = (t as i32, t.fract());
        let [a, b, c, d] = [-1, 0, 1, 2].map(|k| &self.all[(i + k).clamp(0, last) as usize]);
        std::array::from_fn(|n| b[n] + 0.5 * f * (c[n] - a[n] + f * (2.0 * a[n] - 5.0 * b[n] + 4.0 * c[n] - d[n] + f * (3.0 * (b[n] - c[n]) + d[n] - a[n]))))
    }
}

/// Those that go about on the snow at the same time: when each has come down,
/// from this one's own beginning, until when it stays, and what it does.
#[derive(Default)]
pub(super) struct Others(pub(super) Vec<(f32, f32, Arc<Track<HOLDS>>)>);

impl Others {
    /// Whether one of them is or will be that near to a place, from one time
    /// to another.
    pub(super) fn come_near(&self, at: [f32; 2], r: f32, (from, to): (f32, f32)) -> bool {
        const EACH: f32 = 0.25;
        self.0.iter().filter(|(came, leaves, _)| *came < to && *leaves > from).any(|(came, leaves, track)| {
            (0..=((to - from) / EACH) as usize).map(|n| from + n as f32 * EACH).filter(|t| (*came..*leaves).contains(t)).any(|t| {
                let v = track.at(t - came);
                (v[AT] - at[0]).hypot(v[AT + 1] - at[1]) < r
            })
        })
    }
}

/// How near one bird lets another come.
pub(super) const ROOM: f32 = 0.22;

/// A number that goes to where it is wanted as a muscle takes it there: it
/// sets out and arrives softly, and does not swing past.
#[derive(Clone, Copy)]
pub(super) struct Eased {
    pub(super) is: f32,
    pub(super) rate: f32,
}

impl Eased {
    pub(super) fn new(is: f32) -> Self {
        Self { is, rate: 0.0 }
    }

    /// One moment on; the larger `quick` the sooner it is there.
    pub(super) fn to(&mut self, wants: f32, quick: f32) {
        let (off, keeps) = (self.is - wants, (-quick * D).exp());
        let push = self.rate + quick * off;
        self.is = wants + (off + push * D) * keeps;
        self.rate = (self.rate - quick * push * D) * keeps;
    }
}

/// A foot: where it was, where it is set down next, and when it is lifted for
/// that, is there, and how high it goes between.
#[derive(Clone, Copy)]
pub(super) struct Foot {
    pub(super) from: [f32; 2],
    pub(super) to: [f32; 2],
    pub(super) lifts: f32,
    pub(super) lands: f32,
    pub(super) high: f32,
}

impl Foot {
    /// Where it is, and how high it is held.
    pub(super) fn at(&self, t: f32) -> ([f32; 2], f32) {
        let u = ((t - self.lifts) / (self.lands - self.lifts)).clamp(0.0, 1.0);
        let go = step(0.0, 1.0, u);
        ([0, 1].map(|c| self.from[c] + (self.to[c] - self.from[c]) * go), self.high * (PI * u).sin().max(0.0))
    }
}

/// The turn from one way to another, the short way round.
pub(super) fn bearing(from: f32, to: f32) -> f32 {
    (to - from + 3.0 * PI).rem_euclid(TAU) - PI
}
