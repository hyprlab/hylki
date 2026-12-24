//! What moves in Holo Mode, and when: the window coming apart and
//! together again, and the sheets walking through the stack. No drawing
//! here, only where everything stands at a moment.

use super::camera::{pose_at, smooth, Layout, Pose, Rect, DEEPEST};
use super::place::Place;

/// A message by its account and id, as the list and the reader key it.
pub(crate) type Key = (u32, u32);

/// How long the window takes to come apart into the room, in milliseconds.
/// Coming back is the same film run backward, `BACK` times as fast.
pub(super) const TURN_MS: f32 = 1980.0;
const BACK: f32 = 1.9;

/// A sheet that comes later, on its own: how long it takes, and how long
/// each waits for the one before it.
const ARRIVE_MS: f32 = 620.0;
const ARRIVE_GAP_MS: f32 = 45.0;
const LEAVE_MS: f32 = 480.0;

/// How stiff the walk through the stack is.
const PULL: f32 = 12.5;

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
    /// How brightly its line glows, 0 to 1.
    pub(super) glow: f32,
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
/// How long a line takes to light up, and to go out again.
const LIGHT_MS: f32 = 160.0;
const FADE_MS: f32 = 420.0;
/// The room's own time runs round in this many seconds: whatever moves by it
/// comes back to where it began then.
pub(super) const LOOP_SECS: f64 = 600.0;
/// How long the room takes to start moving, to stop, and to come or go.
const DRIFT_MS: f32 = 1600.0;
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
    /// The window's clock: 0 whole, `TURN_MS` the room.
    pub(super) at: f32,
    pub(super) sheets: Vec<Sheet>,
    pub(super) pieces: Vec<Piece>,
    /// The way walked through the stack so far, in sheets, for the room's
    /// dust and rays.
    pub(super) travel: f32,
    travel_speed: f32,
    travel_target: f32,
    /// How far the window has made room for a message being written.
    aside: f32,
    aside_speed: f32,
    pub(super) writing: bool,
    desk: Option<Desk>,
    pub(super) desk_glow: f32,
    /// The room's own time, and how fast it runs, 0 to 1.
    time: f64,
    pace: f32,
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

    /// How brightly a sheet's line answers as the wave goes by, 0 to 1.
    pub(super) fn lights(&self, x: f32, y: f32) -> f32 {
        let past = self.past(x, y);
        (-(past / if past < 0.0 { 0.07 } else { 0.20 }).powi(2)).exp()
    }
}

/// `at` moved toward `to` by `by`; whether that moved it.
fn toward(at: &mut f32, to: f32, by: f32) -> bool {
    let was = *at;
    *at = if was < to { (was + by).min(to) } else { (was - by).max(to) };
    *at != was
}

/// How far along something is that starts at `from` and takes `over`.
fn along(at: f32, from: f32, over: f32) -> f32 {
    ((at - from) / over).clamp(0.0, 1.0)
}

fn ease(t: f32) -> f32 {
    if t < 0.5 {
        4.0 * t * t * t
    } else {
        1.0 - (-2.0 * t + 2.0).powi(3) / 2.0
    }
}

fn hump(t: f32) -> f32 {
    (t.clamp(0.0, 1.0) * std::f32::consts::PI).sin().max(0.0)
}

/// One step of a spring that goes to its target without overshooting.
fn spring(at: &mut f32, speed: &mut f32, target: f32, secs: f32) {
    // In closed form, so a slow frame lands where many quick ones would.
    let off = *at - target;
    let c = *speed + PULL * off;
    let fade = (-PULL * secs).exp();
    *at = target + (off + c * secs) * fade;
    *speed = (*speed - PULL * c * secs) * fade;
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
        let mut rect = layout.paper;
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
                    rect = origin.lerp(&layout.paper, e);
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
            at: 0.0,
            sheets: Vec::new(),
            pieces: Vec::new(),
            travel: 0.0,
            travel_speed: 0.0,
            travel_target: 0.0,
            aside: 0.0,
            aside_speed: 0.0,
            writing: false,
            desk: None,
            desk_glow: 0.0,
            time: 0.0,
            pace: 0.0,
            place: Place::Plain,
            was_in: Place::Plain,
            turned: 1.0,
            from: (0.5, 0.0),
            haste: 1.0,
        }
    }

    /// The window as it is laid out at this moment.
    pub(super) fn layout(&self, width: f32, height: f32) -> Layout {
        Layout::between(width, height, self.aside)
    }

    /// How far the way is cleared for writing, 0 to 1.
    pub(super) fn aside(&self) -> f32 {
        self.aside
    }

    /// Bring up the sheet to write on.
    pub(super) fn open_desk(&mut self) {
        self.writing = true;
        self.desk = Some(Desk::Coming(0.0));
        self.desk_glow = 0.0;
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
        self.desk == Some(Desk::Here) && self.phase == Phase::Rest && self.aside == 1.0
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
        Some(Placed { rect, pose, paper: 1.0 })
    }

    /// Light the line of one sheet and let the others go out: the stack's
    /// `lit`, or the one being written on. Whether anything changed.
    pub(super) fn light(&mut self, lit: Option<Key>, desk: bool, ms: f32) -> bool {
        let step = |glow: &mut f32, on: bool| {
            toward(glow, f32::from(u8::from(on)), ms / if on { LIGHT_MS } else { FADE_MS })
        };
        let mut changed = step(&mut self.desk_glow, desk);
        for s in &mut self.sheets {
            changed |= step(&mut s.glow, lit == Some(s.key));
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
        toward(&mut self.pace, f32::from(u8::from(on && self.place.lives())), ms / DRIFT_MS);
        let faded = toward(&mut self.turned, 1.0, ms * self.haste / TURN_PLACE_MS);
        // Slow in and slow out.
        let pace = f64::from(self.pace * self.pace * (3.0 - 2.0 * self.pace));
        self.time = (self.time + f64::from(ms) / 1000.0 * pace) % LOOP_SECS;
        faded || self.pace > 0.0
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
                glow: 0.0,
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
        if let Some(steps) = steps {
            self.travel_target += steps.clamp(-4.0, 4.0);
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
                glow: 0.0,
            });
            if !at_end {
                late += ARRIVE_GAP_MS;
            }
        }
    }

    /// Everything where it is going, at once: the desktop asks for no
    /// motion.
    pub(super) fn finish(&mut self) {
        match self.phase {
            Phase::In => (self.at, self.phase) = (TURN_MS, Phase::Rest),
            Phase::Out => (self.at, self.phase) = (0.0, Phase::Gone),
            _ => {}
        }
        self.sheets.retain(|s| s.leaving.is_none());
        for s in &mut self.sheets {
            (s.slot, s.speed, s.arrived, s.wait) = (s.target, 0.0, 1.0, 0.0);
        }
        (self.travel, self.travel_speed) = (self.travel_target, 0.0);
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
            spring(&mut s.slot, &mut s.speed, s.target, secs);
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
        spring(&mut self.travel, &mut self.travel_speed, self.travel_target, secs);
        let target = self.aside_target();
        spring(&mut self.aside, &mut self.aside_speed, target, secs);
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
            || self.travel != self.travel_target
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

    /// How fast the room goes by as the stack is walked, 0 to 1. Only space
    /// does: a landscape stays where it is.
    pub(super) fn rush(&self) -> f32 {
        if self.place == Place::Space { (self.travel_speed.abs() / 7.0).min(1.0) } else { 0.0 }
    }

    /// And how fast the room goes by, which a change of place sets going too.
    pub(super) fn surge(&self) -> f32 {
        self.rush().max(0.85 * hump(self.turned))
    }

    /// How far the lens splits the colors at the window's corners, in
    /// pixels.
    pub(super) fn split(&self) -> f32 {
        20.0 * hump(self.at / 1300.0) + 7.0 * self.rush()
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
mod tests {
    use super::*;

    fn layout() -> Layout {
        Layout::new(1400.0, 900.0)
    }

    fn stack(from: i32) -> Vec<(Key, i32)> {
        (0..16).map(|i| ((1, i as u32), i - from)).collect()
    }

    fn entered() -> Scene {
        let mut s = Scene::new();
        let rows: Vec<_> = stack(2)
            .into_iter()
            .map(|(k, p)| {
                let r = if p == 0 {
                    Rect::new(640.0, 47.0, 760.0, 853.0)
                } else {
                    Rect::new(260.0, 47.0 + 80.0 * k.1 as f32, 380.0, 80.0)
                };
                (k, p, Some(r))
            })
            .collect();
        s.turn_in(vec![Rect::new(0.0, 0.0, 260.0, 900.0)], &rows);
        s
    }

    fn run(s: &mut Scene, ms: f32) {
        for _ in 0..(ms / 16.0) as usize {
            s.step(16.0);
        }
    }

    /// The first frame is the window as it was, to the pixel, so putting
    /// the room up changes nothing on screen.
    #[test]
    fn it_starts_as_the_window_itself() {
        let mut s = entered();
        s.step(0.0);
        let l = layout();
        for (sheet, p) in s.placed(&l) {
            assert_eq!(p.rect, sheet.origin.unwrap());
            assert_eq!((p.paper, p.pose.alpha, p.pose.z), (0.0, 1.0, 0.0));
        }
        let (from, piece) = s.placed_pieces(&l)[0];
        assert_eq!((piece.rect, piece.pose.z), (from, 0.0));
        assert_eq!((s.dim(), s.split()), (0.0, 0.0));
        assert_eq!(s.ring(900.0)[2], 0.0);
    }

    #[test]
    fn it_comes_to_rest_with_the_open_message_in_front() {
        let mut s = entered();
        run(&mut s, 2000.0);
        assert_eq!(s.phase, Phase::Rest);
        assert!(!s.moving() && s.front_settled());
        assert_eq!((s.split(), s.ring(900.0)[2], s.dim()), (0.0, 0.0, 1.0));
        let l = layout();
        let placed = s.placed(&l);
        let (front, p) = placed.last().unwrap();
        assert_eq!((front.key, p.rect, p.paper), ((1, 2), l.paper, 1.0));
        assert!(s.placed_pieces(&l).is_empty());
    }

    /// Only the message that is answered stays beside the reply, and the
    /// others are back once that is gone.
    #[test]
    fn the_stack_is_out_of_sight_while_writing() {
        let mut s = entered();
        run(&mut s, 2000.0);
        let before = s.placed(&layout()).len();
        s.open_desk();
        run(&mut s, 2000.0);
        let l = s.layout(1400.0, 900.0);
        let left: Vec<_> = s.placed(&l).iter().map(|(sheet, p)| (sheet.key, p.pose.alpha)).collect();
        assert_eq!(left, [((1, 2), 1.0)]);
        s.end_desk(DeskEnd::Sent);
        run(&mut s, 2500.0);
        assert_eq!(s.placed(&layout()).len(), before);
    }

    #[test]
    fn the_rows_set_off_one_after_the_other() {
        let mut s = entered();
        run(&mut s, 600.0);
        let come = |id: u32| s.sheets.iter().find(|x| x.key.1 == id).unwrap().arrived;
        assert!(come(3) > come(4) && come(4) > come(5) && come(5) > come(8));
    }

    #[test]
    fn a_step_deeper_brings_the_next_one_forward() {
        let mut s = entered();
        run(&mut s, 2000.0);
        s.set_stack(&stack(3));
        assert!(s.moving() && !s.front_settled());
        run(&mut s, 100.0);
        assert_eq!(s.rush(), 0.0);
        s.stand_in(Place::Space);
        assert!(s.rush() > 0.1);
        s.stand_in(Place::Bliss);
        assert_eq!((s.rush(), s.split()), (0.0, 0.0));
        run(&mut s, 1200.0);
        assert!(s.front_settled() && !s.moving());
        assert_eq!(s.travel, 1.0);
        assert_eq!(s.placed(&layout()).last().unwrap().0.key, (1, 3));
    }

    /// Another folder: the old stack falls away, the new one cascades in.
    #[test]
    fn another_list_replaces_the_stack() {
        let mut s = entered();
        run(&mut s, 2000.0);
        let other: Vec<(Key, i32)> = (0..6).map(|i| ((2, i as u32), i)).collect();
        s.set_stack(&other);
        run(&mut s, 200.0);
        let come = |id: u32| s.sheets.iter().find(|x| x.key == (2, id)).unwrap().arrived;
        assert!(come(0) > come(1) && come(1) > come(2));
        run(&mut s, 2000.0);
        assert_eq!(s.sheets.len(), 6);
        assert!(s.front_settled() && !s.moving());
    }

    #[test]
    fn it_goes_back_to_where_the_rows_are_now() {
        let mut s = entered();
        run(&mut s, 2000.0);
        let to = Rect::new(640.0, 47.0, 700.0, 800.0);
        s.turn_out(vec![], &[((1, 2), Some(to))]);
        run(&mut s, 990.0);
        assert_eq!(s.phase, Phase::Out);
        run(&mut s, 200.0);
        assert_eq!(s.phase, Phase::Gone);
        let l = layout();
        let front = s.sheets.iter().find(|x| x.key == (1, 2)).unwrap().place(&l);
        assert_eq!((front.rect, front.paper), (to, 0.0));
    }

    #[test]
    fn a_click_finds_the_sheet_it_is_on() {
        let mut s = entered();
        run(&mut s, 2000.0);
        let l = layout();
        let c = l.paper;
        assert_eq!(s.pick(&l, c.x + 50.0, c.y + 50.0), Some((1, 2)));
        // Just above the front sheet shows the top of the next.
        assert_eq!(s.pick(&l, 700.0, c.y - 4.0), Some((1, 3)));
        assert_eq!(s.pick(&l, 3.0, 890.0), None);
    }

    #[test]
    fn without_motion_it_is_all_there_at_once() {
        let mut s = entered();
        s.finish();
        assert!(s.front_settled() && !s.moving());
        s.set_stack(&stack(5));
        s.finish();
        assert_eq!(s.placed(&layout()).last().unwrap().0.key, (1, 5));
    }

    #[test]
    fn a_message_is_written_beside_and_sent_off() {
        let mut s = entered();
        run(&mut s, 2000.0);
        s.open_desk();
        assert!(!s.desk_ready());
        run(&mut s, 2000.0);
        assert!(s.desk_ready() && !s.moving());
        let l = s.layout(1400.0, 900.0);
        assert_eq!(s.placed_desk(&l).unwrap().rect, l.desk);
        s.end_desk(DeskEnd::Sent);
        run(&mut s, 3000.0);
        assert!(s.placed_desk(&l).is_none() && !s.moving());
        assert_eq!(s.aside(), 0.0);
        assert_eq!(s.layout(1400.0, 900.0).paper, layout().paper);
    }

    #[test]
    fn one_line_glows_at_a_time() {
        let mut s = entered();
        for _ in 0..100 {
            s.light(Some((1, 2)), false, 16.0);
        }
        assert!(!s.light(Some((1, 2)), false, 16.0));
        for _ in 0..100 {
            s.light(None, true, 16.0);
        }
        assert!(s.sheets.iter().all(|x| x.glow == 0.0));
        assert_eq!(s.desk_glow, 1.0);
    }

    /// Off, the room comes to a stop, so that nothing is drawn at rest.
    #[test]
    fn the_room_moves_only_when_it_may() {
        let mut s = entered();
        s.stand_in(Place::Bliss);
        for _ in 0..200 {
            assert!(s.drift(true, 16.0));
        }
        let at = s.time();
        assert!(at > 0.0 && at < 1.0);
        s.turn_to(Place::Plain, (0.5, 0.0), false);
        assert_eq!(s.places(), (Place::Bliss, Place::Plain));
        assert!(s.turning());
        for _ in 0..200 {
            s.drift(true, 16.0);
        }
        assert!(!s.drift(true, 16.0) && !s.turning());
        assert_eq!(s.wave(&layout()), None);
    }

    /// Nothing of the new place shows at the start, and at the end there is
    /// nothing left to see of the wave.
    #[test]
    fn the_wave_crosses_the_whole_window() {
        let l = layout();
        let mut s = entered();
        s.stand_in(Place::Space);
        s.turn_to(Place::Bliss, (0.2, 0.1), false);
        let start = s.wave(&l).unwrap();
        assert!(start.front < -0.1);
        assert_eq!(start.air(start.from.0, start.from.1), 0.0);
        let mut last = start;
        let mut frames = 0;
        while let Some(wave) = s.wave(&l) {
            assert!(wave.front >= last.front);
            last = wave;
            s.drift(true, 8.0);
            frames += 1;
        }
        assert!(last.front > 1.5);
        assert!([(0.0, 0.0), (l.width, l.height)].iter().all(|c| last.air(c.0, c.1) == 1.0 && last.lights(c.0, c.1) < 0.01));

        s.turn_to(Place::Space, (0.5, 0.0), false);
        s.hurry();
        let mut quick = 0;
        while s.turning() {
            s.drift(true, 8.0);
            quick += 1;
        }
        assert!(quick * 2 < frames);
    }
}
