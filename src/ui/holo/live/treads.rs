//! The prints birds leave in the snow, one for every step. What they do is
//! settled from the start, so all their prints are laid out at once, each with
//! the time it is made at, and treads.glsl shows those that are there by now.

use std::f32::consts::TAU;

use super::super::gl::{Gl, Kept, Table, Uniforms};
use super::birds::Kind;
use super::flock::Bird;
use super::gait::Track;
use super::joints::{FEET, HOLDS, YAW};
use super::lawn::FIELD;

/// What reads them.
pub(super) const TREADS: &str = include_str!("treads.glsl");

/// They are found by the square they lie in: so many of the lawn's go into
/// one of these, a side.
const SQUARE: usize = 4;
const ACROSS: usize = FIELD.1.0 / SQUARE;
const ALONG: usize = FIELD.1.1 / SQUARE;
/// How far from its middle one may still be seen.
const REACH: f32 = 0.055;
/// How wide the table is.
const WIDE: usize = 1024;

/// One print: where, which way it points, when it is made, and whose.
#[derive(Clone, Copy, Debug)]
struct Tread {
    at: [f32; 2],
    yaw: f32,
    made: f32,
    kind: Kind,
}

/// Where the feet came down in a stay: wherever one stands that was moving.
fn trodden(track: &Track<HOLDS>, secs: f32) -> Vec<(f32, [f32; 2], f32)> {
    let last = ((secs * track.rate) as usize).min(track.all.len() - 1);
    let mut all = Vec::new();
    for foot in [FEET, FEET + 3] {
        let at = |n: usize| [track.all[n][foot], track.all[n][foot + 1]];
        let far = |a: [f32; 2], b: [f32; 2]| (a[0] - b[0]).hypot(a[1] - b[1]);
        // The one it is in already.
        let mut own = [f32::MAX; 2];
        for n in 0..last {
            if far(at(n), at(n + 1)) < 1e-5 && far(at(n), own) > 0.005 {
                own = at(n);
                all.push((n as f32 / track.rate, own, track.all[n][YAW]));
            }
        }
    }
    all
}

fn left(birds: &[Bird]) -> Vec<Tread> {
    birds.iter().flat_map(|b| b.walks().flat_map(move |(there, until, track)| trodden(track, until - there).into_iter().map(move |(t, at, yaw)| Tread { at, yaw, made: (there + t).rem_euclid(b.round()), kind: b.kind }))).collect()
}

/// For each square where its prints begin and how many those are, and then
/// all of them, square after square.
fn laid_out(treads: &[Tread]) -> Vec<[f32; 4]> {
    let ([left, near], _, size) = FIELD;
    let size = size * SQUARE as f32;
    let mut squares: Vec<Vec<[f32; 4]>> = vec![Vec::new(); ACROSS * ALONG];
    for t in treads {
        let reach = |v: f32, from: f32, most: usize| [-REACH, REACH].map(|r| ((v + r - from) / size).floor().clamp(0.0, most as f32 - 1.0) as usize);
        let (xs, ys) = (reach(t.at[0], left, ACROSS), reach(t.at[1], near, ALONG));
        let whose = if t.kind == Kind::Dove { 0.0 } else { 10.0 };
        for (x, y) in (ys[0]..=ys[1]).flat_map(|y| (xs[0]..=xs[1]).map(move |x| (x, y))) {
            squares[y * ACROSS + x].push([t.at[0], t.at[1], t.made, whose + t.yaw.rem_euclid(TAU)]);
        }
    }
    let mut all = Vec::with_capacity(squares.len() + 4 * treads.len());
    let mut next = squares.len();
    for some in &squares {
        all.push([next as f32, some.len() as f32, 0.0, 0.0]);
        next += some.len();
    }
    all.extend(squares.into_iter().flatten());
    all.resize(all.len().next_multiple_of(WIDE), [0.0; 4]);
    all
}

/// All of them on the card.
pub(super) struct Treads {
    table: Table,
    round: f32,
}

impl Treads {
    pub(super) fn new(gl: &Gl, birds: &[Bird]) -> Result<Self, String> {
        let all = laid_out(&left(birds));
        Ok(Self { table: gl.table(WIDE as i32, (all.len() / WIDE) as i32, all.as_flattened(), Kept::Fours)?, round: birds.first().map_or(1.0, Bird::round) })
    }

    /// For a program that is in use.
    pub(super) fn show(&self, u: &Uniforms, at: u32, secs: f32) {
        u.table("uTreads", at, self.table).v2("uWhen", secs.rem_euclid(self.round), self.round);
    }

    pub(super) fn close(self, gl: &Gl) {
        gl.drop_table(self.table);
    }
}

#[cfg(test)]
mod tests {
    use super::super::glade::land::{hopped, trod};
    use super::super::joints::AT;
    use super::super::{firs, winter};
    use super::*;

    #[test]
    fn birds_leave_prints_and_step_into_none_of_the_large_ones() {
        for flock in [firs::flock(5), winter::flock(5), firs::flock(977)] {
            let all = left(&flock);
            let (doves, others) = (all.iter().filter(|t| t.kind == Kind::Dove).count(), all.iter().filter(|t| t.kind != Kind::Dove).count());
            println!("{doves} of doves, {others} of others");
            assert!((300..12_000).contains(&doves) && others > 60, "{doves} {others}");
            for t in &all {
                let deep = trod(t.at[0], t.at[1]) + hopped(t.at[0], t.at[1]);
                assert!(deep > -0.02, "{t:?} is {deep} deep in a print");
                assert!((0.0..flock[0].round()).contains(&t.made));
            }
            // Nor do they go over one: they pass by it.
            for bird in &flock {
                for (there, until, track) in bird.walks() {
                    for h in &track.all[..((until - there) * track.rate) as usize] {
                        let (x, y) = (h[AT], h[AT + 1]);
                        assert!(trod(x, y) + hopped(x, y) > -0.02, "{:?} is over a print at {x} {y}", bird.kind);
                    }
                }
            }
        }
    }

    #[test]
    fn each_is_found_where_it_lies() {
        let all = left(&firs::flock(5));
        let table = laid_out(&all);
        let ([x0, y0], _, size) = FIELD;
        let size = size * SQUARE as f32;
        for t in &all {
            let square = ((t.at[1] - y0) / size) as usize * ACROSS + ((t.at[0] - x0) / size) as usize;
            let [from, many, ..] = table[square];
            assert!(table[from as usize..(from + many) as usize].iter().any(|p| p[..3] == [t.at[0], t.at[1], t.made]), "{t:?}");
        }
        let most = table[..ACROSS * ALONG].iter().map(|s| s[1]).fold(0.0, f32::max);
        println!("{} rows, {most} at most in a square", table.len() / WIDE);
    }
}
