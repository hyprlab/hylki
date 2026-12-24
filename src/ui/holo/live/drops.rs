//! Rain on a pane of glass: drops that land, stick, grow into one another
//! and, once they are heavy, run down and take along what is in their way.
//! The pane is 1 high; x is 0 in its middle.

use std::f32::consts::TAU;

use super::shape::Dice;

/// Half the width of the pane, for the widest window there is.
const HALF: f32 = 1.8;
/// The heaviest drop that stays where it is.
const STAYS: f32 = 0.0096;
/// None gets larger than this.
const LARGEST: f32 = 0.021;
/// How many there may be; beads stop landing at that.
pub(super) const MOST: usize = 8192;
const BEADS: usize = 6400;
/// How many land in a second on a pane 1 wide: beads, drops, large drops.
const LANDING: [(f32, (f32, f32)); 3] = [(210.0, (0.0011, 0.0031)), (7.0, (0.0035, 0.0070)), (0.75, (0.0085, 0.0125))];

/// The squares drops are looked up by.
const CELL: f32 = 0.03;
const ACROSS: usize = (2.0 * HALF / CELL) as usize + 3;
const UP: usize = (1.0 / CELL) as usize + 6;

#[derive(Clone, Copy)]
struct Drop {
    x: f32,
    y: f32,
    /// How large, or 0 once another has taken it up.
    r: f32,
    speed: f32,
    /// The speed it is getting to, and for how much longer it will.
    wants: f32,
    until: f32,
    /// How far it ran since it last left a bead behind.
    ran: f32,
    /// Its own, 0 to 63.
    own: u8,
}

#[derive(Clone)]
pub(super) struct Pane {
    drops: Vec<Drop>,
    dice: Dice,
    due: [f32; 3],
    cells: Vec<Vec<u32>>,
    turn: usize,
}

fn cell_of(x: f32, y: f32) -> (usize, usize) {
    let at = |v: f32, most: usize| ((v / CELL) as isize + 1).clamp(0, most as isize - 1) as usize;
    (at(x + HALF, ACROSS), at(y + 2.0 * CELL, UP))
}

fn joined(a: f32, b: f32) -> f32 {
    (a.powi(3) + b.powi(3)).cbrt().min(LARGEST)
}

impl Pane {
    /// A pane it has been raining on for a while.
    pub(super) fn new() -> Self {
        let mut pane = Self { drops: Vec::new(), dice: Dice::new(12), due: [0.0; 3], cells: vec![Vec::new(); ACROSS * UP], turn: 0 };
        for _ in 0..600 {
            pane.go_on(0.1);
        }
        pane
    }

    pub(super) fn go_on(&mut self, secs: f32) {
        // After a pause it does not catch up.
        let secs = secs.clamp(0.0, 0.1);
        self.land(secs);
        self.sort();
        self.turn += 1;
        for n in 0..self.drops.len() {
            if self.drops[n].r > 0.0 {
                self.run(n, secs);
            }
        }
        self.drops.retain(|d| d.r > 0.0 && d.y > -0.06);
    }

    fn land(&mut self, secs: f32) {
        for (kind, (many, sizes)) in LANDING.into_iter().enumerate() {
            self.due[kind] += many * 2.0 * HALF * secs;
            while self.due[kind] >= 1.0 {
                self.due[kind] -= 1.0;
                let full = if kind == 0 { BEADS } else { MOST - 200 };
                if self.drops.len() < full {
                    let (x, y) = (self.dice.between(-HALF, HALF), self.dice.between(-0.02, 1.03));
                    let r = self.dice.between(0.0, 1.0).powi(2);
                    self.add(x, y, sizes.0 + (sizes.1 - sizes.0) * r);
                }
            }
        }
    }

    fn add(&mut self, x: f32, y: f32, r: f32) {
        let own = (self.dice.roll() * 63.99) as u8;
        self.drops.push(Drop { x, y, r, speed: 0.0, wants: 0.0, until: 0.0, ran: 0.0, own });
    }

    fn sort(&mut self) {
        self.cells.iter_mut().for_each(Vec::clear);
        for (n, d) in self.drops.iter().enumerate() {
            let (i, j) = cell_of(d.x, d.y);
            self.cells[j * ACROSS + i].push(n as u32);
        }
    }

    fn run(&mut self, n: usize, secs: f32) {
        let mut d = self.drops[n];
        if d.r > STAYS {
            d.until -= secs;
            if d.until <= 0.0 {
                // It sticks, gives way, and sticks again.
                let heavy = (d.r - STAYS) / (LARGEST - STAYS);
                let eager = self.dice.roll();
                d.wants = if eager < 0.22 { 0.0 } else { (0.015 + 0.30 * heavy) * eager };
                d.until = self.dice.between(0.25, 1.5);
            }
        } else {
            d.wants = 0.0;
        }
        d.speed += (d.wants - d.speed) * (secs * 3.5).min(1.0);
        let by = d.speed * secs;
        if by > 1e-6 {
            d.y -= by;
            d.x += by * 0.28 * (d.y * 31.0 + f32::from(d.own)).sin() * (d.y * 11.0 + 2.0 * f32::from(d.own)).cos();
            d.ran += by;
            if d.ran > 2.6 * d.r && self.drops.len() < MOST - 1 {
                d.ran = -d.r * 2.5 * self.dice.roll();
                let left = d.r * self.dice.between(0.12, 0.34);
                let off = d.r * 0.35 * (TAU * self.dice.roll()).sin();
                self.add(d.x + off, d.y + 2.3 * d.r, left);
                d.r = (d.r.powi(3) - 1.6 * left.powi(3)).max(1e-9).cbrt();
            }
        }
        // What it touches it takes up. Those that lie still, nearly all, look
        // around them only now and then.
        if d.speed < 1e-4 && (n + self.turn) % 8 != 0 {
            self.drops[n] = d;
            return;
        }
        let (i, j) = cell_of(d.x, d.y);
        for j in j.saturating_sub(1)..(j + 2).min(UP) {
            for i in i.saturating_sub(1)..(i + 2).min(ACROSS) {
                for k in 0..self.cells[j * ACROSS + i].len() {
                    let other = self.cells[j * ACROSS + i][k] as usize;
                    let o = self.drops[other];
                    if other == n || o.r <= 0.0 || o.r > d.r {
                        continue;
                    }
                    let near = d.r + 0.45 * o.r;
                    if (o.x - d.x).powi(2) + (o.y - d.y).powi(2) < near * near {
                        let part = (o.r / d.r).powi(3).min(1.0) * 0.5;
                        d.x += (o.x - d.x) * part;
                        d.r = joined(d.r, o.r);
                        self.drops[other].r = 0.0;
                    }
                }
            }
        }
        self.drops[n] = d;
    }

    /// Fours for the shader: where, how large, and its own number with how
    /// far it is drawn out behind the point. Those that run come first.
    pub(super) fn fours(&self, into: &mut Vec<f32>) -> (i32, i32) {
        into.clear();
        let mut put = |running: bool| {
            let mut count = 0;
            for d in self.drops.iter().filter(|d| (d.speed > 0.004) == running) {
                into.extend([d.x, d.y, d.r, f32::from(d.own) + (d.speed * 5.0).min(0.96)]);
                count += 1;
            }
            count
        };
        let running = put(true);
        (running, running + put(false))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_pane_gets_neither_full_nor_dry() {
        let mut pane = Pane::new();
        for _ in 0..2000 {
            pane.go_on(0.04);
            assert!((1200..MOST).contains(&pane.drops.len()), "{}", pane.drops.len());
        }
        assert!(pane.drops.iter().all(|d| d.r > 0.0 && d.r <= LARGEST && d.x.abs() < HALF + 0.2));
        let mut fours = Vec::new();
        let (running, all) = pane.fours(&mut fours);
        assert_eq!(fours.len(), 4 * all as usize);
        assert!((1..200).contains(&running), "{running}");
    }

    #[test]
    fn a_heavy_drop_runs_down_and_a_bead_stays() {
        let mut pane = Pane { drops: Vec::new(), dice: Dice::new(3), due: [-1e6; 3], cells: vec![Vec::new(); ACROSS * UP], turn: 0 };
        pane.add(0.0, 0.9, 0.018);
        pane.add(0.5, 0.9, 0.002);
        // In its way, so it is taken up.
        pane.add(0.0, 0.86, 0.004);
        for _ in 0..100 {
            pane.go_on(0.04);
        }
        let large = pane.drops.iter().max_by(|a, b| a.r.total_cmp(&b.r)).unwrap();
        assert!(large.y < 0.85, "{}", large.y);
        assert!(pane.drops.iter().any(|d| d.x == 0.5 && d.y == 0.9 && d.r == 0.002));
        assert!(!pane.drops.iter().any(|d| d.y == 0.86 && d.r == 0.004));
    }
}
