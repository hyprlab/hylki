//! Rain on a pane of glass. Drops land, stick where they are, and flow into
//! one another when they touch; a heavy one sags until it lets go, runs down
//! where the glass is wet already, and draws a thread of water behind it that
//! drains after it, but for a bead here and there. The pane is 1 high; x is 0 in its middle.

use super::shape::{noise, step, Dice};

/// Half the width of the pane, for the widest window there is.
const HALF: f32 = 1.8;
/// A drop this large lets go where the glass is neither clean nor greasy.
const STAYS: f32 = 0.0100;
/// None gets larger than this; what is more runs off at once.
const LARGEST: f32 = 0.021;
/// How many there may be; the small ones stop landing at `SMALL`.
pub(super) const MOST: usize = 8192;
const SMALL: usize = 5600;
/// How many pieces of thread there may be among them.
const THREADS: usize = 1536;
/// How many land in a second on a pane 1 wide, and how large they are:
/// spray, drops, and large drops that splash.
const LANDING: [(f32, (f32, f32)); 3] = [(150.0, (0.0010, 0.0030)), (6.5, (0.0034, 0.0072)), (0.9, (0.0080, 0.0118))];
/// No step is longer, in seconds, or a drop would jump where it should wobble.
const STEP: f32 = 1.0 / 70.0;

/// The squares drops are looked up by.
const CELL: f32 = 0.03;
const ACROSS: usize = (2.0 * HALF / CELL) as usize + 3;
const UP: usize = (1.0 / CELL) as usize + 6;
/// And those that remember when water last ran there.
const PATH: f32 = 0.005;
const PATHS: (usize, usize) = ((2.0 * HALF / PATH) as usize + 2, (1.0 / PATH) as usize + 2);
/// Glass is as good as dry after this long, in seconds.
const DRIES: f32 = 9.0;

const NONE: u32 = u32::MAX;

#[derive(Clone, Copy)]
struct Drop {
    at: [f32; 2],
    /// How large it would be if it were round; 0 for a place that is free.
    r: f32,
    speed: [f32; 2],
    /// How it is drawn out: along which way, and by how much of its size. The
    /// way back means the same.
    long: [f32; 2],
    /// How fast that changes. Water swings before it comes to rest.
    swing: [f32; 2],
    /// What it comes to rest at: the glass holds it by its rim, so two that
    /// flowed together do not become round.
    rest: [f32; 2],
    /// How far it hangs down in itself, 0 to 1.
    sags: f32,
    runs: bool,
    /// Which one it is flowing into.
    into: u32,
    /// For this long it is still a swelling in a thread.
    fresh: f32,
    /// How far it ran since it last drew a piece of thread, and how far it is
    /// to where it next leaves a bead.
    ran: f32,
    bead: f32,
    /// Its own, 0 to 63.
    own: u8,
}

/// A piece of the thread behind a drop. It only thins out: its water drains
/// after the drop.
#[derive(Clone, Copy)]
struct Thread {
    at: [f32; 2],
    r: f32,
    long: [f32; 2],
    /// How long it lasts in all, in seconds, and how much of that is left.
    lasts: f32,
    left: f32,
}

#[derive(Clone)]
pub(super) struct Pane {
    drops: Vec<Drop>,
    threads: Vec<Thread>,
    /// Places no drop is at, and those that became so just now.
    free: Vec<u32>,
    gone: Vec<u32>,
    dice: Dice,
    due: [f32; 3],
    cells: Vec<Vec<u32>>,
    /// When water last ran at a place.
    paths: Vec<f32>,
    now: f32,
    turn: usize,
}

fn cell_of(x: f32, y: f32) -> (usize, usize) {
    let at = |v: f32, most: usize| ((v / CELL) as isize + 1).clamp(0, most as isize - 1) as usize;
    (at(x + HALF, ACROSS), at(y + 2.0 * CELL, UP))
}

fn path_of(x: f32, y: f32) -> usize {
    let at = |v: f32, most: usize| ((v / PATH) as isize).clamp(0, most as isize - 1) as usize;
    at(y, PATHS.1) * PATHS.0 + at(x + HALF, PATHS.0)
}

/// How hard the glass holds on to what lies at a place: it is never clean.
fn holds(x: f32, y: f32) -> f32 {
    0.78 + 0.34 * noise(x * 23.0 + 90.0, y * 19.0, 5) + 0.22 * noise(x * 71.0 + 90.0, y * 64.0, 6)
}

impl Drop {
    /// How far it reaches toward `way`, which is 1 long.
    fn reach(&self, way: [f32; 2]) -> f32 {
        let long = self.long[0].hypot(self.long[1]);
        if long < 1e-3 {
            return self.r;
        }
        let along = ((way[0] * self.long[0] + way[1] * self.long[1]) / long).powi(2);
        let (far, near) = (1.0 + long, 1.0 / (1.0 + long).sqrt());
        self.r * (far * far * along + near * near * (1.0 - along)).sqrt() * (1.0 + 0.35 * self.sags * way[1].max(0.0))
    }

    fn lies(&self) -> bool {
        !self.runs && self.into == NONE && self.swing[0].abs() + self.swing[1].abs() < 0.02
    }

    /// Push it along `way`, whichever end of it that is.
    fn pull(&mut self, way: [f32; 2], swing: f32, rest: f32) {
        let same = if self.long[0] * way[0] + self.long[1] * way[1] < 0.0 { -1.0 } else { 1.0 };
        for (c, way) in way.into_iter().enumerate() {
            self.swing[c] += same * way * swing;
            self.rest[c] += same * way * rest;
        }
        let long = self.rest[0].hypot(self.rest[1]);
        if long > 0.48 {
            self.rest = self.rest.map(|c| c * 0.48 / long);
        }
    }
}

impl Pane {
    fn dry(seed: u32) -> Self {
        Self {
            drops: Vec::new(),
            threads: Vec::new(),
            free: Vec::new(),
            gone: Vec::new(),
            dice: Dice::new(seed),
            due: [0.0; 3],
            cells: vec![Vec::new(); ACROSS * UP],
            paths: vec![-1e6; PATHS.0 * PATHS.1],
            now: 0.0,
            turn: 0,
        }
    }

    /// A pane it has been raining on for a while.
    pub(super) fn new() -> Self {
        let mut pane = Self::dry(12);
        for _ in 0..700 {
            pane.go_on(0.1);
        }
        pane
    }

    pub(super) fn go_on(&mut self, secs: f32) {
        // After a pause it does not catch up.
        let secs = secs.clamp(0.0, 0.1);
        let steps = (secs / STEP).ceil().max(1.0);
        for _ in 0..steps as usize {
            self.step(secs / steps);
        }
    }

    fn step(&mut self, secs: f32) {
        self.now += secs;
        self.turn += 1;
        self.threads.retain_mut(|t| {
            t.left -= secs;
            t.left > 0.0
        });
        self.land(secs);
        self.sort();
        for n in 0..self.drops.len() {
            if self.drops[n].r <= 0.0 {
                continue;
            }
            if self.drops[n].into != NONE {
                self.flow(n, secs);
                continue;
            }
            // Those that lie still, nearly all, look around only now and then.
            let lies = self.drops[n].lies();
            if lies && (n + self.turn) % 12 != 0 {
                self.drops[n].fresh -= secs;
                continue;
            }
            // The finest dry up, so that old trails go.
            if lies && self.drops[n].r < 0.0014 + 1.6e-5 * f32::from(self.drops[n].own) {
                self.drops[n].r -= 12.0 * secs * 4e-5;
                if self.drops[n].r < 0.0006 {
                    self.drops[n].r = 0.0;
                    self.gone.push(n as u32);
                    continue;
                }
            }
            self.run(n, secs, if lies { 12.0 * secs } else { secs });
            if self.drops[n].at[1] < -0.06 {
                self.drops[n].r = 0.0;
                self.gone.push(n as u32);
            } else {
                self.touch(n);
            }
        }
    }

    fn land(&mut self, secs: f32) {
        for (kind, (many, sizes)) in LANDING.into_iter().enumerate() {
            self.due[kind] += many * 2.0 * HALF * secs;
            while self.due[kind] >= 1.0 {
                self.due[kind] -= 1.0;
                if self.count() > if kind == 0 { SMALL } else { MOST - THREADS - 400 } {
                    continue;
                }
                let at = [self.dice.between(-HALF, HALF), self.dice.between(-0.02, 1.03)];
                // Of the small ones there are the most.
                let r = sizes.0 + (sizes.1 - sizes.0) * self.dice.roll().powf(2.4);
                let hit = [self.dice.about(1.0), self.dice.about(1.0)];
                if let Some(n) = self.add(at, r) {
                    let d = &mut self.drops[n];
                    d.rest = hit.map(|c| c * if kind == 0 { 0.10 } else { 0.22 });
                    d.long = d.rest;
                    d.swing = hit.map(|c| c * if kind == 0 { 0.0 } else { 14.0 });
                }
                if kind == 2 {
                    // It splashes.
                    for _ in 0..3 + (self.dice.roll() * 7.0) as usize {
                        let (s, c) = (self.dice.roll() * std::f32::consts::TAU).sin_cos();
                        let off = r * self.dice.between(1.5, 3.8);
                        let small = r * self.dice.between(0.07, 0.20);
                        self.add([at[0] + off * c, at[1] + off * s], small);
                    }
                }
            }
        }
    }

    fn count(&self) -> usize {
        self.drops.len() - self.free.len() - self.gone.len()
    }

    fn add(&mut self, at: [f32; 2], r: f32) -> Option<usize> {
        let own = (self.dice.roll() * 63.99) as u8;
        let drop = Drop { at, r, speed: [0.0; 2], long: [0.0; 2], swing: [0.0; 2], rest: [0.0; 2], sags: 0.0, runs: false, into: NONE, fresh: 0.0, ran: 0.0, bead: 0.0, own };
        if let Some(n) = self.free.pop() {
            self.drops[n as usize] = drop;
            return Some(n as usize);
        }
        if self.drops.len() == MOST - THREADS {
            return None;
        }
        self.drops.push(drop);
        Some(self.drops.len() - 1)
    }

    fn sort(&mut self) {
        // A step has gone by, so nothing flows there any more.
        self.free.append(&mut self.gone);
        self.cells.iter_mut().for_each(Vec::clear);
        for (n, d) in self.drops.iter().enumerate().filter(|(_, d)| d.r > 0.0) {
            let (i, j) = cell_of(d.at[0], d.at[1]);
            self.cells[j * ACROSS + i].push(n as u32);
        }
    }

    /// How wet the glass is there, 0 to 1.
    fn wet(&self, x: f32, y: f32) -> f32 {
        (1.0 - (self.now - self.paths[path_of(x, y)]) / DRIES).clamp(0.0, 1.0)
    }

    /// One drop is drawn into another: a neck forms, and what is in the small
    /// one goes over through it.
    fn flow(&mut self, n: usize, secs: f32) {
        let mut d = self.drops[n];
        // The other may itself be on its way into a third.
        if self.drops[d.into as usize].into != NONE {
            d.into = self.drops[d.into as usize].into;
        }
        let to = d.into as usize;
        let mut o = self.drops[to];
        if o.r <= 0.0 {
            d.into = NONE;
            self.drops[n] = d;
            return;
        }
        let off = [d.at[0] - o.at[0], d.at[1] - o.at[1]];
        let far = off[0].hypot(off[1]).max(1e-6);
        let way = off.map(|c| c / far);
        // The smaller it is the harder its skin presses.
        let part = (secs / (0.035 + 7.0 * d.r)).min(1.0);
        let had = d.r.powi(3);
        let (goes, was) = (if d.r < 0.0007 { had } else { had * part }, o.r.powi(3));
        let share = goes / (was + goes);
        // What comes in from a side moves the middle that way, and draws the
        // whole out toward there.
        for c in 0..2 {
            o.at[c] += off[c] * share * 0.85;
            o.speed[c] += (d.speed[c] - o.speed[c]) * share;
        }
        // The small ones draw themselves up round again.
        let keeps = if d.r < 0.0032 && o.r < 0.0042 { 0.10 } else { 0.75 };
        o.pull(way, 26.0 * share.sqrt() * (secs * 20.0).min(1.0), keeps * share);
        o.r = (was + goes).cbrt().min(LARGEST);
        o.fresh = 0.0;
        d.r = (had - goes).max(0.0).cbrt();
        for c in 0..2 {
            d.at[c] -= off[c] * (part * 0.55).min(1.0);
            d.long[c] += (way[c] * 0.35 - d.long[c]) * part;
        }
        if goes == had || d.r < 0.0004 {
            d.r = 0.0;
            self.gone.push(n as u32);
        }
        self.drops[to] = o;
        self.drops[n] = d;
    }

    /// How a drop moves, and what shape that gives it. One that lay still is
    /// asked only now and then, whether it still does: `since` is how long ago
    /// that was.
    fn run(&mut self, n: usize, secs: f32, since: f32) {
        let mut d = self.drops[n];
        let [x, y] = d.at;
        d.fresh -= since;
        let wet = self.wet(x, y - 1.1 * d.r);
        // Once it runs it takes more to stop it.
        let least = STAYS * holds(x, y) * (1.0 - 0.22 * wet) * if d.runs { 0.76 } else { 1.0 };
        let heavy = (d.r / least).powi(2);
        d.runs = heavy > 1.0 && d.fresh <= 0.0;
        // Before it lets go it hangs.
        let sags = if d.runs { 0.55 + 6.0 * -d.speed[1] } else { 0.55 * step(0.30, 1.0, heavy) };
        d.sags += (sags.clamp(0.0, 1.0) - d.sags) * (since * 5.0).min(1.0);
        if d.runs {
            let falls = -(0.016 + 0.055 * (heavy - 1.0)).min(0.32) * (1.0 + 0.6 * wet);
            // It goes where the glass is wet, and is turned aside by dirt.
            let ahead = y - 1.3 * d.r;
            let side = self.wet(x + 1.1 * d.r, ahead) - self.wet(x - 1.1 * d.r, ahead);
            let dirt = (2.0 * noise(x * 26.0 + 70.0, y * 8.0 + 0.13 * f32::from(d.own), 9) - 1.0).powi(3) + 0.35 * (noise(x * 70.0 + 70.0, y * 40.0, 10) - 0.5);
            let aside = (0.85 * side + 1.1 * dirt * (1.0 - 0.6 * wet)).clamp(-0.75, 0.75) * -falls;
            d.speed[0] += (aside - d.speed[0]) * (secs * 9.0).min(1.0);
            d.speed[1] += (falls - d.speed[1]) * (secs * 4.5).min(1.0);
            let by = [d.speed[0] * secs, d.speed[1] * secs];
            d.at = [x + by[0], y + by[1]];
            let went = by[0].hypot(by[1]);
            d.ran += went;
            // Where it went it is drawn out toward, as long as it is fast.
            let fast = d.speed[0].hypot(d.speed[1]).max(1e-6);
            let long = (0.10 + 1.1 * fast).min(0.42);
            let towards = [-d.speed[0] / fast * long, -d.speed[1] / fast * long];
            let same = if d.rest[0] * towards[0] + d.rest[1] * towards[1] < 0.0 { -1.0 } else { 1.0 };
            for c in 0..2 {
                d.rest[c] += (same * towards[c] - d.rest[c]) * (went / (1.6 * d.r)).min(1.0);
            }
            let wide = (0.6 * d.r / PATH) as i32;
            for k in -wide..=wide {
                self.paths[path_of(d.at[0] + k as f32 * PATH, d.at[1])] = self.now;
            }
            self.leave(&mut d, fast, went);
        } else {
            d.speed = [0.0; 2];
            d.ran = 0.0;
        }
        // Its skin draws it back to its shape, past it, and back again: a
        // large one slowly, a small one so fast that nobody sees it.
        let stiff = 2300.0 * (0.007 / d.r.max(0.003)).powf(1.5);
        let slows = (-secs * 9.5).exp();
        for c in 0..2 {
            d.swing[c] = (d.swing[c] + (d.rest[c] - d.long[c]) * stiff * secs) * slows;
            d.long[c] += d.swing[c] * secs;
        }
        let long = d.long[0].hypot(d.long[1]);
        if long > 0.75 {
            d.long = d.long.map(|c| c * 0.75 / long);
            d.swing = d.swing.map(|c| c * 0.5);
        }
        self.drops[n] = d;
    }

    /// What a drop leaves behind where it ran: a thread for a moment, and now
    /// and then a bead that the thread breaks off from.
    fn leave(&mut self, d: &mut Drop, fast: f32, went: f32) {
        let way = d.speed.map(|c| c / fast);
        let tail = |d: &Drop, back: f32| {
            let back = d.reach([0.0, 1.0]) * 1.12 + back;
            [d.at[0] - way[0] * back, d.at[1] - way[1] * back]
        };
        // It wets the glass, which costs it some of itself.
        d.r *= 1.0 - 0.45 * went;
        // Now thicker, now thinner, but never from one piece to the next.
        let swell = noise(d.at[1] * 45.0, f32::from(d.own) * 3.7, 8);
        let thick = d.r * (0.16 + 0.12 * swell);
        while d.ran > thick {
            d.ran -= thick;
            let lasts = 0.16 + 0.60 * noise(d.at[1] * 14.0, f32::from(d.own) * 5.3, 11);
            if self.threads.len() < THREADS {
                self.threads.push(Thread { at: tail(d, d.ran), r: thick, long: way.map(|c| c * 0.7), lasts, left: lasts });
            }
        }
        d.bead -= went;
        if d.bead > 0.0 {
            return;
        }
        // Most are next to nothing, a few are drops of their own, and there is
        // no saying where the next one comes.
        let r = d.r * (0.07 + 0.36 * self.dice.roll().powi(3));
        d.bead = d.r * (0.6 - 8.5 * self.dice.roll().max(1e-3).ln());
        let mut at = tail(d, 0.0);
        at[0] += self.dice.about(0.32) * d.r;
        let shape = [self.dice.about(0.16), self.dice.about(0.16)];
        if let Some(n) = self.add(at, r) {
            let bead = &mut self.drops[n];
            (bead.fresh, bead.long, bead.rest) = (0.5, shape, shape);
            d.r = (d.r.powi(3) - r.powi(3)).max(1e-9).cbrt();
        }
    }

    /// Which others a drop touches: the smaller of two flows into the larger.
    fn touch(&mut self, n: usize) {
        let d = self.drops[n];
        if d.fresh > 0.0 {
            return;
        }
        let (i, j) = cell_of(d.at[0], d.at[1]);
        for j in j.saturating_sub(1)..(j + 2).min(UP) {
            for i in i.saturating_sub(1)..(i + 2).min(ACROSS) {
                for k in 0..self.cells[j * ACROSS + i].len() {
                    let other = self.cells[j * ACROSS + i][k] as usize;
                    let o = self.drops[other];
                    if other == n || o.r <= 0.0 || o.into != NONE {
                        continue;
                    }
                    let off = [o.at[0] - d.at[0], o.at[1] - d.at[1]];
                    let far = off[0].hypot(off[1]).max(1e-6);
                    // What it has just left hangs back.
                    if o.fresh > 0.0 && d.runs && off[1] > 0.0 {
                        continue;
                    }
                    let way = off.map(|c| c / far);
                    if far > (d.reach(way) + o.reach(way.map(|c| -c))) * 1.06 {
                        continue;
                    }
                    if o.r > d.r {
                        self.drops[n].into = other as u32;
                        self.drops[other].fresh = 0.0;
                        return;
                    }
                    self.drops[other].into = n as u32;
                }
            }
        }
    }

    /// One that has gone into another is no bump on it any more.
    fn shows(&self, d: &Drop) -> f32 {
        if d.into == NONE {
            // A bead swells as the thread round it goes.
            return 1.0 - 1.4 * d.fresh.max(0.0);
        }
        let o = &self.drops[d.into as usize];
        let off = [d.at[0] - o.at[0], d.at[1] - o.at[1]];
        let far = off[0].hypot(off[1]).max(1e-6);
        step(0.45, 1.05, far / o.reach(off.map(|c| c / far)).max(1e-6))
    }

    /// For the shader, two fours each: where, how large, and its own number,
    /// which is below 0 for a piece of thread;
    /// then how it is drawn out, how it sags, and how much of it still shows.
    /// Those that run come first, and how many of them there are.
    pub(super) fn fours(&self, first: &mut Vec<[f32; 4]>, second: &mut Vec<[f32; 4]>) -> (i32, i32) {
        first.clear();
        second.clear();
        let mut put = |running: bool| {
            for d in self.drops.iter().filter(|d| d.r > 0.0 && d.runs == running) {
                first.push([d.at[0], d.at[1], d.r, f32::from(d.own)]);
                second.push([d.long[0], d.long[1], d.sags, self.shows(d)]);
            }
            first.len() as i32
        };
        let running = put(true);
        put(false);
        for t in &self.threads {
            first.push([t.at[0], t.at[1], t.r * (t.left / t.lasts).powf(0.7), -1.0]);
            second.push([t.long[0], t.long[1], 0.0, 1.0]);
        }
        (running, first.len() as i32)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn water(pane: &Pane) -> f32 {
        pane.drops.iter().map(|d| d.r.powi(3)).sum()
    }

    fn still(seed: u32) -> Pane {
        Pane { due: [-1e6; 3], ..Pane::dry(seed) }
    }

    #[test]
    fn the_pane_gets_neither_full_nor_dry() {
        let mut pane = Pane::new();
        let (mut fours, mut more) = (Vec::new(), Vec::new());
        let mut ran = 0;
        for _ in 0..1500 {
            pane.go_on(0.04);
            assert!((1200..MOST).contains(&pane.count()), "{}", pane.count());
            let (running, all) = pane.fours(&mut fours, &mut more);
            assert!(fours.len() == all as usize && more.len() == all as usize && running <= 150, "{running} {all}");
            ran += running;
        }
        // At most times some are on their way.
        assert!((1500..90_000).contains(&ran), "{ran}");
        for d in pane.drops.iter().filter(|d| d.r > 0.0) {
            assert!(d.r <= LARGEST && d.at[0].abs() < HALF + 0.2 && d.long[0].hypot(d.long[1]) <= 0.7501, "{} {:?} {:?}", d.r, d.at, d.long);
        }
    }

    #[test]
    fn a_heavy_drop_runs_down_and_a_bead_stays() {
        let mut pane = still(3);
        pane.add([0.0, 0.9], 0.019);
        pane.add([0.5, 0.9], 0.003);
        for _ in 0..80 {
            pane.go_on(0.04);
        }
        let large = pane.drops.iter().max_by(|a, b| a.r.total_cmp(&b.r)).unwrap();
        assert!(large.at[1] < 0.85 && large.r < 0.019, "{:?} {}", large.at, large.r);
        assert!(pane.drops.iter().any(|d| d.at == [0.5, 0.9] && d.r == 0.003));
        // It left beads, not a string of them, and some of itself on the glass.
        assert!((4..60).contains(&pane.count()), "{}", pane.count());
        let left = water(&pane) / (0.019_f32.powi(3) + 0.003_f32.powi(3));
        assert!((0.3..0.99).contains(&left), "{left}");
        // Its thread is no longer than where it was just now.
        assert!(pane.threads.iter().all(|t| t.at[1] - large.at[1] < 0.45));
    }

    #[test]
    fn two_that_touch_become_one_and_not_at_once() {
        let mut pane = still(4);
        pane.add([0.0, 0.5], 0.006);
        pane.add([0.0095, 0.5], 0.004);
        let had = water(&pane);
        let mut steps = 0;
        let mut longest = 0.0_f32;
        while pane.count() > 1 {
            pane.go_on(STEP);
            steps += 1;
            longest = longest.max(pane.drops.iter().map(|d| d.long[0].abs()).fold(0.0, f32::max));
            assert!(steps < 200);
        }
        assert!(steps > 4 && longest > 0.08, "{steps} {longest}");
        for _ in 0..100 {
            pane.go_on(0.04);
        }
        let one = pane.drops.iter().find(|d| d.r > 0.0).unwrap();
        assert!((water(&pane) / had - 1.0).abs() < 0.01);
        // It lies where most of its water was, longer toward the other.
        assert!((0.0005..0.005).contains(&one.at[0]) && one.rest[0].abs() > 0.05 && one.lies(), "{:?} {:?}", one.at, one.rest);
    }
}
