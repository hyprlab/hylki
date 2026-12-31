//! What moves in Holo Mode, and when: the window coming apart and
//! together again, and the sheets walking through the stack. No drawing
//! here, only where everything stands at a moment.

use super::camera::{pose_at, smooth, Layout, Pose, Rect, DEEPEST, MAIL_WIDE};
use super::lift;
use super::place::Place;
use super::relax::{drifts, sink, Calm};

/// A message by its account and id, as the list and the reader key it.
pub(crate) type Key = (u32, u32);

/// How long the window takes to come apart into the room, in milliseconds.
/// Coming back is the same film run backward, `BACK` times as fast.
pub(super) const TURN_MS: f32 = 1980.0;
const BACK: f32 = 1.9;
/// How fast either goes when it is asked for slowly.
const SLOWLY: f32 = 0.25;

/// A sheet that comes later, on its own: how long it takes, and how long
/// each waits for the one before it.
const ARRIVE_MS: f32 = 620.0;
const ARRIVE_GAP_MS: f32 = 45.0;
const LEAVE_MS: f32 = 480.0;

/// How stiff the walk through the stack is.
const PULL: f32 = 12.5;
/// How stiff the flight through space is that goes with it: one spring after
/// the other, so that it gathers speed slowly and loses it slowly.
const FLY_PULL: f32 = 5.0;
/// The most it falls behind, in sheets: with a key held down it flies on at
/// one speed.
const FLY_BEHIND: f32 = 2.4;

#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Phase {
    /// The room is up and the clock stands.
    Rest,
    In,
    Out,
    /// The window is whole again.
    Gone,
}

#[derive(Clone, Debug)]
pub(super) struct Sheet {
    pub(super) key: Key,
    pub(super) slot: f32,
    speed: f32,
    target: f32,
    /// Its row in the list (the reader, for the open message), where it
    /// comes from and goes back to.
    pub(super) origin: Option<Rect>,
    /// 0 where it came from, 1 in the stack.
    arrived: f32,
    wait: f32,
    /// Off the list: how far it has fallen away.
    leaving: Option<f32>,
    /// How far it is pulled up behind the others for its heading to be read,
    /// 0 to 1 at an even pace.
    pub(super) raised: f32,
    /// How far it has sunk away for the place alone to be seen, 0 to 1 at an
    /// even pace.
    pub(super) away: f32,
    /// It was cut to another width than sheets are now, which it keeps: so
    /// many times that of the front one.
    cut: f32,
}

/// The sheet a message is being written on.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Desk {
    /// Rising from below, so far of the way.
    Coming(f32),
    Here,
    /// Sent: off into the depth.
    Sent(f32),
    /// Put away: down where it came from.
    Dropped(f32),
}

/// What becomes of a message that was being written.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum DeskEnd {
    Sent,
    Dropped,
}

const DESK_IN_MS: f32 = 680.0;
const DESK_SENT_MS: f32 = 900.0;
const DESK_DROP_MS: f32 = 460.0;
/// How long a sheet takes to come up out of the stack, and to go back. The
/// slower one is what keeps the pointer on the next as it passes from sheet
/// to sheet.
const RAISE_MS: f32 = 250.0;
const LOWER_MS: f32 = 380.0;
/// The room's own time runs round in this many seconds: whatever moves by it
/// comes back to where it began then.
pub(super) const LOOP_SECS: f64 = 600.0;
/// How long the room takes to start moving, to stop, and to come or go.
const DRIFT_MS: f32 = 1600.0;
/// And how long to start again once someone looks at it again: it comes back
/// to life rather than going off.
const ROUSE_MS: f32 = 4500.0;
/// How long one place takes to turn into another, and how much faster it
/// goes with a third one waiting.
const TURN_PLACE_MS: f32 = 2300.0;
const HURRY: f32 = 2.6;

/// A piece of the window that is neither the message nor a row: it drops
/// away behind them.
#[derive(Clone, Copy, Debug)]
pub(super) struct Piece {
    pub(super) rect: Rect,
}

/// A thing to draw, where it stands.
#[derive(Clone, Copy, Debug)]
pub(super) struct Placed {
    pub(super) rect: Rect,
    pub(super) pose: Pose,
    /// 0 still a piece of the window, 1 all page.
    pub(super) paper: f32,
}

pub(super) struct Scene {
    pub(super) phase: Phase,
    /// How wide a sheet gets.
    pub(super) most: f32,
    /// The window's clock: 0 whole, `TURN_MS` the room.
    pub(super) at: f32,
    /// The window comes apart, or together, slowly for the fun of it.
    pub(super) slowly: bool,
    pub(super) sheets: Vec<Sheet>,
    pub(super) calm: Calm,
    pub(super) pieces: Vec<Piece>,
    /// The way walked through the stack so far, in sheets, for the room's
    /// dust and rays.
    pub(super) travel: f32,
    /// The messages stand in the stack, and going through that is a flight
    /// through the scene. In the list and on the wall it stays where it is.
    pub(super) flies: bool,
    travel_speed: f32,
    /// What it goes after, which itself goes after the target.
    lead: f32,
    lead_speed: f32,
    travel_target: f32,
    /// How far the window has made room for a message being written.
    aside: f32,
    aside_speed: f32,
    pub(super) writing: bool,
    desk: Option<Desk>,
    /// The room's own time, and how fast it runs, 0 to 1.
    time: f64,
    pace: f32,
    /// It stood still for want of anyone looking, and takes its time to
    /// start again.
    dozed: bool,
    /// Where the stack stands, where it stood before, and how far the one
    /// has taken the other's place.
    place: Place,
    was_in: Place,
    turned: f32,
    /// Where in the window that starts, as a part of its width and height,
    /// and how fast it goes.
    from: (f32, f32),
    haste: f32,
}

/// The wave one place turns into another behind, in window pixels.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Wave {
    pub(super) from: (f32, f32),
    /// From there to the farthest corner.
    pub(super) reach: f32,
    /// How far it has come, in reaches: below 0 it has yet to start.
    pub(super) front: f32,
    /// How much of the way the change has come, 0 to 1.
    pub(super) turned: f32,
}

impl Wave {
    /// How far past a point it is, in reaches.
    fn past(&self, x: f32, y: f32) -> f32 {
        self.front - (x - self.from.0).hypot(y - self.from.1) / self.reach
    }

    /// How much of the new place's air is around a point.
    pub(super) fn air(&self, x: f32, y: f32) -> f32 {
        smooth(0.0, 0.22, self.past(x, y))
    }
}

/// `at` moved toward `to` by `by`; whether that moved it.
pub(super) fn toward(at: &mut f32, to: f32, by: f32) -> bool {
    let was = *at;
    *at = if was < to { (was + by).min(to) } else { (was - by).max(to) };
    *at != was
}

/// How far along something is that starts at `from` and takes `over`.
fn along(at: f32, from: f32, over: f32) -> f32 {
    ((at - from) / over).clamp(0.0, 1.0)
}

pub(super) fn ease(t: f32) -> f32 {
    if t < 0.5 {
        4.0 * t * t * t
    } else {
        1.0 - (-2.0 * t + 2.0).powi(3) / 2.0
    }
}

pub(super) fn hump(t: f32) -> f32 {
    (t.clamp(0.0, 1.0) * std::f32::consts::PI).sin().max(0.0)
}

/// One step of a spring that goes to its target without overshooting, the
/// faster the harder it pulls.
pub(super) fn spring(at: &mut f32, speed: &mut f32, target: f32, pull: f32, secs: f32) {
    // In closed form, so a slow frame lands where many quick ones would.
    let off = *at - target;
    let c = *speed + pull * off;
    let fade = (-pull * secs).exp();
    *at = target + (off + c * secs) * fade;
    *speed = (*speed - pull * c * secs) * fade;
    if (*at - target).abs() < 0.0008 && speed.abs() < 0.01 {
        *at = target;
        *speed = 0.0;
    }
}

impl Sheet {
    /// How far the sheet has come, by the window's clock while it runs.
    fn progress(&self, at: f32) -> f32 {
        let rank = self.target.abs();
        if rank < 0.5 {
            along(at, 70.0, 900.0)
        } else {
            along(at, 240.0 + 68.0 * (rank - 1.0).min(11.0), 940.0)
        }
    }

    pub(super) fn is_front(&self) -> bool {
        self.target == 0.0 && self.leaving.is_none()
    }

    pub(super) fn is_leaving(&self) -> bool {
        self.leaving.is_some()
    }

    fn place(&self, layout: &Layout) -> Placed {
        // Standing back for a sheet in front; one already past stays past.
        let mut pose = pose_at(self.slot + layout.back * smooth(-1.0, 0.0, self.slot));
        let home = if self.cut == 1.0 {
            layout.paper
        } else {
            let p = layout.paper;
            Rect::new(p.x + p.w * (1.0 - self.cut) / 2.0, p.y, p.w * self.cut, p.h)
        };
        let mut rect = home;
        let t = self.arrived;
        let e = ease(t);
        let mut paper = 1.0;
        if t < 1.0 {
            match self.origin {
                Some(origin) => {
                    let front = self.target == 0.0;
                    // A row swings out past the front sheet's near side and
                    // goes round behind it, where it can be seen to go.
                    let up = if front { 190.0 } else { -260.0 };
                    rect = origin.lerp(&home, e);
                    if !front {
                        let side = if origin.x + origin.w / 2.0 > layout.width * 0.62 { 1.0 } else { -1.0 };
                        rect.x += side * 0.36 * layout.width * hump(t);
                        rect.y -= 0.10 * layout.height * hump(t);
                        pose.turn += side * 0.42 * hump(t);
                    }
                    pose.z = pose.z * e + up * hump(t);
                    pose.dy *= e;
                    pose.tilt = pose.tilt * e + if front { -0.20 } else { 0.34 } * hump(t);
                    pose.turn += if front { 0.10 } else { 0.0 } * hump(t);
                    pose.bend = pose.bend * e + if front { 58.0 } else { 34.0 } * hump(t);
                    pose.alpha = 1.0 + (pose.alpha - 1.0) * smooth(0.5, 1.0, t);
                    pose.fog *= e;
                    pose.blur *= e;
                    paper = if front { smooth(0.35, 0.72, t) } else { smooth(0.16, 0.46, t) };
                }
                // Not on screen in the list: up out of the depth.
                None => {
                    pose.z -= 1500.0 * (1.0 - e);
                    pose.dy += 260.0 * (1.0 - e);
                    pose.tilt += 0.5 * (1.0 - e);
                    pose.alpha *= smooth(0.05, 0.6, t);
                }
            }
        }
        if let Some(l) = self.leaving {
            let side = if self.key.1.is_multiple_of(2) { 1.0 } else { -1.0 };
            pose.z -= 380.0 * l * l;
            pose.dy += 620.0 * l * l;
            pose.roll += 0.30 * side * l;
            pose.tilt += 0.5 * l;
            pose.alpha *= 1.0 - smooth(0.35, 1.0, l);
        }
        rect.y += pose.dy;
        Placed { rect, pose, paper }
    }
}

impl Scene {
    pub(super) fn new() -> Self {
        Self {
            phase: Phase::Gone,
            most: MAIL_WIDE,
            at: 0.0,
            slowly: false,
            sheets: Vec::new(),
            calm: Calm::default(),
            pieces: Vec::new(),
            travel: 0.0,
            flies: true,
            travel_speed: 0.0,
            lead: 0.0,
            lead_speed: 0.0,
            travel_target: 0.0,
            aside: 0.0,
            aside_speed: 0.0,
            writing: false,
            desk: None,
            time: 0.0,
            pace: 0.0,
            dozed: false,
            place: Place::Plain,
            was_in: Place::Plain,
            turned: 1.0,
            from: (0.5, 0.0),
            haste: 1.0,
        }
    }

    /// One of sheets at most so wide.
    pub(super) fn of(most: f32) -> Self {
        Self { most, ..Self::new() }
    }

    /// The window as it is laid out at this moment.
    pub(super) fn layout(&self, width: f32, height: f32) -> Layout {
        Layout::between(width, height, self.most, self.aside)
    }

    /// Sheets are cut to another width from now on, `times` as wide as those
    /// there are.
    pub(super) fn cut(&mut self, most: f32, times: f32) {
        self.most = most;
        for s in &mut self.sheets {
            s.cut /= times;
        }
    }

    /// How far the way is cleared for writing, 0 to 1.
    pub(super) fn aside(&self) -> f32 {
        self.aside
    }

    /// Bring up the sheet to write on.
    pub(super) fn open_desk(&mut self) {
        self.writing = true;
        self.desk = Some(Desk::Coming(0.0));
    }

    pub(super) fn end_desk(&mut self, end: DeskEnd) {
        self.writing = false;
        if self.desk.is_some() {
            self.desk = Some(match end {
                DeskEnd::Sent => Desk::Sent(0.0),
                DeskEnd::Dropped => Desk::Dropped(0.0),
            });
        }
    }

    /// Whether the sheet to write on lies ready.
    pub(super) fn desk_ready(&self) -> bool {
        self.desk == Some(Desk::Here) && self.phase == Phase::Rest && self.aside == 1.0 && self.calm.is_over(&self.sheets)
    }

    /// The sheet being written on, where it is now.
    pub(super) fn placed_desk(&self, layout: &Layout) -> Option<Placed> {
        let mut rect = layout.desk;
        let mut pose = Pose { alpha: 1.0, ..Pose::default() };
        match self.desk? {
            Desk::Here => {}
            Desk::Coming(t) => {
                let left = (1.0 - t).powi(3);
                pose.dy = 0.95 * layout.height * left;
                pose.z = 170.0 * hump(t.powf(0.7));
                pose.tilt = -0.80 * left;
                pose.bend = 70.0 * left;
                pose.alpha = smooth(0.0, 0.25, t);
            }
            Desk::Sent(t) => {
                // Lifted a little first, then away to where the lines of
                // depth meet.
                let e = t * t * (3.0 - 2.0 * t);
                pose.z = 120.0 * hump((t * 3.0).min(1.0)) - 5200.0 * t.powi(3);
                rect.x += (layout.width / 2.0 - rect.x - rect.w / 2.0) * e * e;
                pose.dy = -0.10 * layout.height * e;
                pose.tilt = 0.95 * e;
                pose.turn = -0.55 * hump(t);
                pose.roll = 0.22 * e;
                pose.bend = 46.0 * hump(t);
                pose.alpha = 1.0 - smooth(0.80, 1.0, t);
            }
            Desk::Dropped(t) => {
                pose.dy = 1.05 * layout.height * t * t;
                pose.tilt = -0.55 * t;
                pose.roll = 0.05 * t;
                pose.alpha = 1.0 - smooth(0.65, 1.0, t);
            }
        }
        rect.y += pose.dy;
        let mut placed = Placed { rect, pose, paper: 1.0 };
        sink(&mut placed, self.calm.tile(None, 1), 0.35, layout);
        Some(placed)
    }

    /// Pull up the sheet the pointer is on and let the others go back.
    /// Whether anything changed.
    pub(super) fn raise(&mut self, over: Option<Key>, ms: f32) -> bool {
        let mut changed = false;
        for s in &mut self.sheets {
            // The front one lies as it is, under the live message.
            let up = over == Some(s.key) && s.target > 0.0 && s.leaving.is_none();
            changed |= toward(&mut s.raised, f32::from(u8::from(up)), ms / if up { RAISE_MS } else { LOWER_MS });
        }
        changed
    }

    /// Start out in `place`.
    pub(super) fn stand_in(&mut self, place: Place) {
        (self.was_in, self.place, self.turned) = (place, place, 1.0);
    }

    /// Go over to `place`, behind a wave that starts `from` there in the
    /// window, or be there `at_once`.
    pub(super) fn turn_to(&mut self, place: Place, from: (f32, f32), at_once: bool) {
        (self.from, self.haste) = (from, 1.0);
        self.was_in = self.place;
        self.place = place;
        self.turned = if at_once { 1.0 } else { 0.0 };
    }

    pub(super) fn stands_in(&self) -> Place {
        self.place
    }

    pub(super) fn turning(&self) -> bool {
        self.turned < 1.0
    }

    /// Another place is wanted already: get this one over with.
    pub(super) fn hurry(&mut self) {
        self.haste = HURRY;
    }

    /// The place before and the place now.
    pub(super) fn places(&self) -> (Place, Place) {
        (self.was_in, self.place)
    }

    /// The wave between the two, while there is one.
    pub(super) fn wave(&self, layout: &Layout) -> Option<Wave> {
        if !self.turning() {
            return None;
        }
        let (w, h) = (layout.width, layout.height);
        let from = (self.from.0 * w, self.from.1 * h);
        let reach = from.0.max(w - from.0).hypot(from.1.max(h - from.1));
        // Off at once, as it was asked for, and slower as it widens. It ends
        // with the last corner as clear as the rest.
        let t = self.turned;
        let way = 1.0 - (1.0 - t).powf(1.45);
        Some(Wave { from, reach, front: -0.12 + 1.70 * way, turned: smooth(0.0, 1.0, t) })
    }

    /// Let the room's time run on, or come to a stop with `on` off, and one
    /// place turn into another. Whether there is anything new to see.
    pub(super) fn drift(&mut self, on: bool, ms: f32) -> bool {
        self.fly(ms / 1000.0);
        let on = on && self.place.lives();
        toward(&mut self.pace, f32::from(u8::from(on)), ms / if on && self.dozed { ROUSE_MS } else { DRIFT_MS });
        self.dozed &= self.pace < 1.0;
        let faded = toward(&mut self.turned, 1.0, ms * self.haste / TURN_PLACE_MS);
        // Slow in and slow out.
        let pace = f64::from(self.pace * self.pace * (3.0 - 2.0 * self.pace));
        self.time = (self.time + f64::from(ms) / 1000.0 * pace) % LOOP_SECS;
        faded || self.pace > 0.0
    }

    /// Nobody looks: the next start is a slow one. `at_once` when there is
    /// not even anyone to see it come to a stop.
    pub(super) fn doze(&mut self, at_once: bool) {
        self.dozed = true;
        if at_once {
            self.pace = 0.0;
        }
    }

    /// The flight goes on after the stack has come to rest.
    fn fly(&mut self, secs: f32) {
        if self.place != Place::Space {
            return self.land();
        }
        spring(&mut self.lead, &mut self.lead_speed, self.travel_target, FLY_PULL, secs);
        spring(&mut self.travel, &mut self.travel_speed, self.lead, FLY_PULL, secs);
    }

    fn land(&mut self) {
        (self.lead, self.travel) = (self.travel_target, self.travel_target);
        (self.lead_speed, self.travel_speed) = (0.0, 0.0);
    }

    pub(super) fn flying(&self) -> bool {
        self.travel != self.travel_target
    }

    /// The room's time as a part of its round, 0 to 1.
    pub(super) fn time(&self) -> f32 {
        (self.time / LOOP_SECS) as f32
    }

    /// Start taking the window apart. `stack` is the open message's (place
    /// 0) and its neighbours', each with its row's rectangle.
    pub(super) fn turn_in(&mut self, pieces: Vec<Rect>, stack: &[(Key, i32, Option<Rect>)]) {
        self.phase = Phase::In;
        self.at = 0.0;
        self.pieces = pieces.into_iter().map(|rect| Piece { rect }).collect();
        self.sheets = stack
            .iter()
            .map(|&(key, place, origin)| Sheet {
                key,
                slot: resting(place),
                speed: 0.0,
                target: resting(place),
                origin,
                arrived: 0.0,
                wait: 0.0,
                leaving: None,
                raised: 0.0,
                away: 0.0,
                cut: 1.0,
            })
            .collect();
    }

    /// Put the window together again, from wherever the clock is. The
    /// window has changed meanwhile, so the pieces and the rows are new.
    pub(super) fn turn_out(&mut self, pieces: Vec<Rect>, rows: &[(Key, Option<Rect>)]) {
        self.phase = Phase::Out;
        self.pieces = pieces.into_iter().map(|rect| Piece { rect }).collect();
        self.sheets.retain(|s| s.leaving.is_none());
        for sheet in &mut self.sheets {
            sheet.origin = rows.iter().find(|(k, _)| *k == sheet.key).and_then(|(_, r)| *r);
        }
    }

    /// The stack as the list has it now: sheets walk to their new places,
    /// those gone from it fall away, new ones come in.
    pub(super) fn set_stack(&mut self, stack: &[(Key, i32)]) {
        let place_of = |key: Key| stack.iter().find(|(k, _)| *k == key).map(|(_, p)| *p);
        let steps = self
            .sheets
            .iter()
            .filter(|s| s.leaving.is_none())
            .find_map(|s| Some(s.target - resting(place_of(s.key)?)).filter(|d| *d != 0.0));
        if let Some(steps) = steps.filter(|_| self.flies) {
            self.travel_target = (self.travel_target + steps).clamp(self.travel - FLY_BEHIND, self.travel + FLY_BEHIND);
        }
        for sheet in &mut self.sheets {
            match place_of(sheet.key) {
                Some(place) => {
                    sheet.target = resting(place);
                    sheet.leaving = None;
                }
                None if sheet.leaving.is_none() => {
                    // Walked out of reach at either end, or off the list.
                    let past = sheet.slot <= -0.95 || sheet.slot >= DEEPEST as f32 - 0.5;
                    sheet.leaving = Some(if past { 1.0 } else { 0.0 });
                }
                None => {}
            }
        }
        let walking = self.sheets.iter().any(|s| s.leaving.is_none());
        let mut late = 0.0;
        for &(key, place) in stack {
            if self.sheets.iter().any(|s| s.key == key) {
                continue;
            }
            let target = resting(place);
            // The next one at the back comes in from behind with the walk;
            // one already past waits there unseen.
            let at_end = walking && !(0..DEEPEST - 1).contains(&place);
            self.sheets.push(Sheet {
                key,
                slot: if at_end && place > 0 { DEEPEST as f32 } else { target },
                speed: 0.0,
                target,
                origin: None,
                arrived: if at_end { 1.0 } else { 0.0 },
                wait: late,
                leaving: None,
                raised: 0.0,
                away: self.calm.begins(),
                cut: 1.0,
            });
            if !at_end {
                late += ARRIVE_GAP_MS;
            }
        }
    }

    /// How fast the film runs now. In the room everything is as ever.
    pub(super) fn pace(&self) -> f32 {
        if self.slowly && matches!(self.phase, Phase::In | Phase::Out) { SLOWLY } else { 1.0 }
    }

    /// Everything where it is going, at once: the desktop asks for no
    /// motion.
    pub(super) fn finish(&mut self) {
        self.finish_stack();
        self.land();
    }

    /// The same, but for the flight through space, which is seen behind it.
    pub(super) fn finish_stack(&mut self) {
        match self.phase {
            Phase::In => (self.at, self.phase) = (TURN_MS, Phase::Rest),
            Phase::Out => (self.at, self.phase) = (0.0, Phase::Gone),
            _ => {}
        }
        self.sheets.retain(|s| s.leaving.is_none());
        for s in &mut self.sheets {
            (s.slot, s.speed, s.arrived, s.wait) = (s.target, 0.0, 1.0, 0.0);
        }
        (self.aside, self.aside_speed) = (self.aside_target(), 0.0);
        self.desk = self.desk.filter(|_| self.writing).map(|_| Desk::Here);
    }

    fn aside_target(&self) -> f32 {
        f32::from(u8::from(self.writing))
    }

    pub(super) fn step(&mut self, ms: f32) {
        match self.phase {
            Phase::In => {
                self.at = (self.at + ms).min(TURN_MS);
                if self.at >= TURN_MS {
                    self.phase = Phase::Rest;
                }
            }
            Phase::Out => {
                self.at = (self.at - ms * BACK).max(0.0);
                if self.at <= 0.0 {
                    self.phase = Phase::Gone;
                }
            }
            _ => {}
        }
        let turning = self.phase != Phase::Rest;
        let at = self.at;
        let secs = ms / 1000.0;
        for s in &mut self.sheets {
            spring(&mut s.slot, &mut s.speed, s.target, PULL, secs);
            if turning {
                s.arrived = s.progress(at);
            } else if s.wait > 0.0 {
                s.wait -= ms;
            } else if s.arrived < 1.0 {
                s.arrived = (s.arrived + ms / ARRIVE_MS).min(1.0);
            }
            if let Some(l) = &mut s.leaving {
                *l += ms / LEAVE_MS;
            }
        }
        self.sheets.retain(|s| s.leaving.is_none_or(|l| l < 1.0));
        let target = self.aside_target();
        spring(&mut self.aside, &mut self.aside_speed, target, PULL, secs);
        self.desk = self.desk.and_then(|desk| {
            let on = |t: f32, over: f32| Some(t + ms / over).filter(|t| *t < 1.0);
            match desk {
                Desk::Here => Some(Desk::Here),
                Desk::Coming(t) => Some(on(t, DESK_IN_MS).map_or(Desk::Here, Desk::Coming)),
                Desk::Sent(t) => on(t, DESK_SENT_MS).map(Desk::Sent),
                Desk::Dropped(t) => on(t, DESK_DROP_MS).map(Desk::Dropped),
            }
        });
    }

    pub(super) fn moving(&self) -> bool {
        matches!(self.phase, Phase::In | Phase::Out)
            || self.aside != self.aside_target()
            || self.desk.is_some_and(|d| d != Desk::Here)
            || self
                .sheets
                .iter()
                .any(|s| s.slot != s.target || s.arrived < 1.0 || s.leaving.is_some())
    }

    /// Whether `key` has a sheet, even one on its way out.
    pub(super) fn has(&self, key: Key) -> bool {
        self.sheets.iter().any(|s| s.key == key)
    }

    /// The sheet in front, or on its way there.
    pub(super) fn front(&self) -> Option<Key> {
        self.sheets.iter().find(|s| s.is_front()).map(|s| s.key)
    }

    /// How far that has sunk away, and where in the window it came from.
    pub(super) fn front_away(&self) -> f32 {
        self.sheets.iter().find(|s| s.is_front()).map_or(self.calm.begins(), |s| s.away)
    }

    pub(super) fn front_origin(&self) -> Option<Rect> {
        self.sheets.iter().find(|s| s.is_front()).and_then(|s| s.origin)
    }

    /// Whether the stack has a sheet to walk to there: 1 behind the front
    /// one, -1 before it.
    pub(super) fn has_place(&self, place: i32) -> bool {
        self.sheets
            .iter()
            .any(|s| s.leaving.is_none() && s.target == resting(place))
    }

    /// The stack's messages, the front one first.
    pub(super) fn by_distance(&self) -> Vec<Key> {
        let mut all: Vec<&Sheet> = self.sheets.iter().filter(|s| s.leaving.is_none()).collect();
        // One already past is seen last, but as soon as the way turns back.
        let rank = |s: &Sheet| if s.target < 0.0 { 1.5 } else { s.target };
        all.sort_by(|a, b| rank(a).total_cmp(&rank(b)));
        all.iter().map(|s| s.key).collect()
    }

    /// The front sheet stands still, flat to the window.
    pub(super) fn front_settled(&self) -> bool {
        self.phase == Phase::Rest
            && self.aside == self.aside_target()
            && self.calm.is_over(&self.sheets)
            && self
                .sheets
                .iter()
                .any(|s| s.is_front() && (s.slot - s.target).abs() < 0.004 && s.arrived >= 1.0)
    }

    /// The sheets to draw, the deepest first.
    pub(super) fn placed(&self, layout: &Layout) -> Vec<(&Sheet, Placed)> {
        let mut all: Vec<(&Sheet, Placed)> = self
            .sheets
            .iter()
            .map(|s| (s, self.place(s, layout)))
            .filter(|(_, p)| p.pose.alpha > 0.002)
            .collect();
        all.sort_by(|a, b| b.0.slot.total_cmp(&a.0.slot));
        if self.phase == Phase::Rest && self.aside < 1.0 {
            lift::raise(layout, 1.0 - self.aside, &mut all);
        }
        all
    }

    /// Where `sheet` stands. All but the front one draw back into the dark
    /// while a message is being written, the deepest first, and come again
    /// the other way round.
    fn place(&self, sheet: &Sheet, layout: &Layout) -> Placed {
        let mut placed = sheet.place(layout);
        let wait = 0.4 * (1.0 - (sheet.slot / DEEPEST as f32).clamp(0.0, 1.0));
        let away = smooth(wait, wait + 0.6, self.aside) * smooth(0.0, 1.0, sheet.slot);
        placed.pose.z -= 520.0 * away;
        placed.pose.alpha *= 1.0 - away;
        sink(&mut placed, sheet.away, drifts(sheet.slot.max(0.0).round() as usize), layout);
        placed
    }

    /// The window's own pieces, dropping away one after the other, each
    /// with the rectangle it is cut from.
    pub(super) fn placed_pieces(&self, layout: &Layout) -> Vec<(Rect, Placed)> {
        if matches!(self.phase, Phase::Rest | Phase::Gone) {
            return Vec::new();
        }
        self.pieces
            .iter()
            .enumerate()
            .filter_map(|(i, piece)| {
                let t = along(self.at, 28.0 * i.min(10) as f32, 700.0);
                let e = t * t * (0.4 + 0.6 * t);
                let middle = piece.rect.x + piece.rect.w / 2.0 - layout.width / 2.0;
                let mut rect = piece.rect;
                rect.y += 300.0 * e;
                let pose = Pose {
                    z: -1250.0 * e,
                    tilt: 0.95 * e,
                    turn: -0.55 * e * (middle / layout.width * 2.0).clamp(-1.0, 1.0),
                    bend: 26.0 * hump(t),
                    alpha: 1.0 - smooth(0.30, 0.95, t),
                    fog: 0.75 * e,
                    blur: 2.6 * e,
                    ..Pose::default()
                };
                (pose.alpha > 0.002).then_some((piece.rect, Placed { rect, pose, paper: 0.0 }))
            })
            .collect()
    }

    /// How much of the window's ground has given way to the room.
    pub(super) fn dim(&self) -> f32 {
        smooth(0.0, 820.0, self.at)
    }

    /// How fast space goes by as the stack is walked, 0 to 1.
    pub(super) fn rush(&self) -> f32 {
        if self.place == Place::Space { (self.travel_speed.abs() / 3.6).min(1.0) } else { 0.0 }
    }

    /// How far the room comes nearer while it turns into another.
    pub(super) fn surge(&self) -> f32 {
        0.85 * hump(self.turned)
    }

    /// How far the lens splits the colors at the window's corners, in
    /// pixels. Not while the stack is walked, or the stars would shift.
    pub(super) fn split(&self) -> f32 {
        20.0 * hump(self.at / 1300.0)
    }

    /// The ring that sweeps out from the paper: its radius, width and
    /// strength. `reach` is from its middle to the farthest corner.
    pub(super) fn ring(&self, reach: f32) -> [f32; 3] {
        let t = (self.at / 1150.0).clamp(0.0, 1.0);
        [
            reach * 1.12 * (1.0 - (1.0 - t).powf(1.7)),
            60.0 + 0.16 * reach * t,
            if t >= 1.0 { 0.0 } else { hump(t).powf(0.8) },
        ]
    }

    /// The sheet at a point of the window, the nearest first.
    pub(super) fn pick(&self, layout: &Layout, x: f32, y: f32) -> Option<Key> {
        if self.phase != Phase::Rest {
            return None;
        }
        self.placed(layout)
            .iter()
            .rev()
            .filter(|(s, p)| p.pose.alpha > 0.4 && !s.is_leaving())
            .find(|(_, p)| layout.project_rect(&p.rect, p.pose.z).contains(x, y))
            .map(|(s, _)| s.key)
    }
}

/// The slot a place in the stack rests at: everything already read past
/// waits just out of sight in front.
fn resting(place: i32) -> f32 {
    if place < 0 {
        -1.0
    } else {
        place.min(DEEPEST) as f32
    }
}

#[cfg(test)]
mod tests;
