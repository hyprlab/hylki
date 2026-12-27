//! All the animals of a winter wood: its birds and its rabbits, as those who
//! draw them want them.

use super::birds::{self, Kind};
use super::flock::{self, Bird};
use super::joints::Pose;
use super::perches::{Lawn, Wood};
use super::rabbits;
use super::shape::{Shape, V3};
use super::warren::{self, Rabbit};

pub(super) enum Animal {
    Bird(Bird),
    Rabbit(Rabbit),
}

/// How many kinds of them there are, each with as many parts.
pub(super) const KINDS: usize = Kind::ALL.len() + 1;

/// The parts of each kind.
pub(super) fn parts() -> Vec<Vec<Shape>> {
    Kind::ALL.map(birds::build).into_iter().chain([rabbits::build()]).collect()
}

/// All that live there, another way each time by `seed`.
pub(super) fn gather(wood: &Wood, seed: u32) -> Vec<Animal> {
    let lawn = Lawn::new(wood);
    let birds = flock::gather(wood, &lawn, seed);
    let round = birds.first().map_or(600.0, |b| b.round);
    let rabbits = warren::gather(&lawn, &birds, round, seed);
    birds.into_iter().map(Animal::Bird).chain(rabbits.into_iter().map(Animal::Rabbit)).collect()
}

impl Animal {
    /// Which of the kinds it is.
    pub(super) fn kind(&self) -> usize {
        match self {
            Self::Bird(b) => b.kind as usize,
            Self::Rabbit(_) => Kind::ALL.len(),
        }
    }

    pub(super) fn pose(&self, secs: f32) -> Pose {
        match self {
            Self::Bird(b) => b.pose(secs),
            Self::Rabbit(r) => r.pose(secs),
        }
    }

    /// The limb it left last, how long ago, and how much snow falls off that.
    pub(super) fn shook(&self, secs: f32) -> Option<(V3, f32, f32)> {
        let Self::Bird(b) = self else { return None };
        b.shook(secs).map(|(at, since)| (at, since, if b.kind == Kind::Owl { 0.45 } else { 0.18 }))
    }
}
