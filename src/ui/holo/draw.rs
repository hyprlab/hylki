//! One frame of Holo Mode, on the card: the room, the window's
//! pieces and the sheets in it, the two arrows, and the lens it is all
//! seen through.

use std::collections::HashMap;

use glow::HasContext;
use gtk::gdk;

use super::arrows;
use super::cubes::{self, Cubes};
use super::camera::{smooth, Layout, Pose, Rect, EYE, RADIUS};
use super::gl::{Canvas, Gl, Mesh, Picture, Program, Uniforms};
use super::lamp::{self, LampLook};
use super::waves::{self, Trio};
use super::lift::{self, Heading};
use super::live::{fit, Hues, Moment, Pace, Wants};
use super::place::{Made, Place, Room};
use super::scene::{Key, Placed, Scene, Wave};
use super::shove::Bend;
use super::slabs;
use super::sway::Stance;

mod carry;
mod glass;
mod reel;
mod tiles;

pub(super) use carry::{Carried, Lay, What};
use carry::Parcels;
use glass::{Spare, Tally};
pub(super) use reel::ReelView;
use reel::Slip;
pub(super) use tiles::WallView;
use tiles::Thumb;

type Rgb = [f32; 3];

/// The most colors the shaders take.
const MOST: usize = 8;

/// The colors of the room and the paper.
#[derive(Clone, Debug)]
pub(super) struct Look {
    /// The window's own ground, which the room grows out of.
    pub(super) ground: Rgb,
    pub(super) paper: Rgb,
    /// What those two are on their way to.
    aim: [Rgb; 2],
    /// The accounts' colors in their order, at least one.
    colors: Vec<Rgb>,
    weights: Vec<Rgb>,
}

/// The page of the sheet being written on, which is no message's.
pub(super) const DESK: Key = (u32::MAX, u32::MAX);

/// Without accounts there is still a light on.
const NO_ACCOUNT: Rgb = [0.36, 0.52, 0.86];

pub(super) fn rgb(c: &gdk::RGBA) -> Rgb {
    [c.red(), c.green(), c.blue()]
}

impl Look {
    pub(super) fn new(ground: &gdk::RGBA, paper: &gdk::RGBA, accounts: &[(u32, gdk::RGBA)]) -> Self {
        let mut colors: Vec<Rgb> = Vec::new();
        for (_, c) in accounts {
            let c = rgb(c);
            if colors.len() < MOST && !colors.contains(&c) {
                colors.push(c);
            }
        }
        if colors.is_empty() {
            colors.push(NO_ACCOUNT);
        }
        Self {
            ground: rgb(ground),
            paper: rgb(paper),
            aim: [rgb(ground), rgb(paper)],
            weights: weights(&colors),
            colors,
        }
    }

    /// The colors for the scenes.
    pub(super) fn hues(&self) -> Hues {
        Hues::new(&self.colors)
    }

    /// Come to its ground and paper from those of `old`.
    pub(super) fn come_from(&mut self, old: &Look) {
        (self.ground, self.paper) = (old.ground, old.paper);
    }

    /// One frame of that. Says whether something changed.
    pub(super) fn settle(&mut self, ms: f32) -> bool {
        if [self.ground, self.paper] == self.aim {
            return false;
        }
        let by = 1.0 - (-ms / 90.0).exp();
        for (now, aim) in [&mut self.ground, &mut self.paper].into_iter().zip(self.aim) {
            for (now, aim) in now.iter_mut().zip(aim) {
                *now = if (*now - aim).abs() < 0.003 { aim } else { *now + (aim - *now) * by };
            }
        }
        true
    }
}

/// What the lens splits light into: the accounts' colors, weighed so that
/// they add up to white again.
fn weights(colors: &[Rgb]) -> Vec<Rgb> {
    let mut taps = colors.to_vec();
    if let [only] = colors {
        taps.push(only.map(|c| 1.0 - c));
    }
    // A little of everything in each, or a channel no account has would
    // come out black.
    let sum: Rgb = std::array::from_fn(|c| taps.iter().map(|t| t[c] + 0.06).sum());
    taps.iter()
        .map(|t| std::array::from_fn(|c| (t[c] + 0.06) / sum[c]))
        .collect()
}

/// An arrow as it is held, and whether there is anywhere to go.
#[derive(Clone, Copy, Debug)]
pub(super) struct Arrow {
    pub(super) stance: Stance,
    pub(super) usable: f32,
}

/// The controls, one above the other on their canvas.
const ROWS: i32 = 7;

pub(super) struct View<'a> {
    pub(super) layout: &'a Layout,
    pub(super) scene: &'a Scene,
    /// The buffer, in its own pixels.
    pub(super) size: (i32, i32),
    pub(super) look: &'a Look,
    pub(super) wants: Wants,
    pub(super) deeper: Arrow,
    pub(super) nearer: Arrow,
    /// How far the arrows have come up, the three under them that say how the
    /// messages stand, and the switch and the waves.
    pub(super) arrows: f32,
    pub(super) cubed: f32,
    pub(super) kept: f32,
    pub(super) cubes: &'a Cubes,
    pub(super) slabs: &'a slabs::Set,
    pub(super) sheaf: &'a slabs::Set,
    pub(super) lamp: LampLook,
    pub(super) waves: &'a Trio,
    /// How each of them is bent out of shape, in the layout's order.
    pub(super) bends: [Bend; 7],
    /// The wall of all messages, as far as it is up.
    pub(super) wall: Option<WallView<'a>>,
    /// The list of messages, as far as that is.
    pub(super) reel: Option<ReelView<'a>>,
}

/// A page on the card, and the one it takes the place of while that fades.
struct Leaf {
    page: Picture,
    was: Option<Picture>,
    turned: f32,
}

/// Put `page` in the place of `key`'s: at once, or with `fade` over it.
fn turn_leaf(gl: &Gl, leaves: &mut HashMap<Key, Leaf>, key: Key, page: Picture, fade: bool) {
    let mut was = None;
    if let Some(old) = leaves.remove(&key) {
        let mut gone = vec![old.was];
        if fade { was = Some(old.page) } else { gone.push(Some(old.page)) }
        for picture in gone.into_iter().flatten() {
            gl.drop_picture(picture);
        }
    }
    let turned = if was.is_some() { 0.0 } else { 1.0 };
    leaves.insert(key, Leaf { page, was, turned });
}

/// How long a page takes to give way to a truer one.
const TURN_PAGE_MS: f32 = 190.0;

/// How much of the room shows through a sheet wholly in the haze.
const GLASS: f32 = 0.42;

/// What a sheet has on it.
#[derive(Clone, Copy, Default)]
struct Dress<'a> {
    page: Option<&'a Picture>,
    /// What it had before, and how much of the new one shows.
    was: Option<&'a Picture>,
    turned: f32,
    /// The strip that says which message it is, and how much of that shows.
    name: Option<&'a Leaf>,
    named: f32,
    /// The heading it has while pulled up, and how much of that shows.
    head: Option<&'a Picture>,
    headed: f32,
    /// Whether it is a sheet of paper and not a piece of the window.
    paper: bool,
    /// How much finer its corners are, for a sheet smaller than the paper:
    /// 0 as on that, toward 1.
    small: f32,
    /// How much of a glass it is: the farther back, the more of the room
    /// shows through it, and of that alone.
    glass: f32,
    /// How much of that shows through it wherever it is.
    see: f32,
    /// How low it lies over what is behind it, 1 for close: the less its
    /// shadow spreads.
    low: f32,
    /// The part of the window it was.
    from: Option<([f32; 4], (f32, f32))>,
}

impl Dress<'_> {
    fn radius(&self) -> f32 {
        RADIUS * (1.0 - 0.6 * self.small)
    }
}

pub(super) struct Painter {
    gl: Gl,
    sheet: Program,
    shadow: Program,
    /// Where the stack stands, and while that changes where it stood.
    rooms: Vec<Room>,
    turn: Program,
    lens: Program,
    arrow: Program,
    control: Program,
    grid: Mesh,
    solid: Mesh,
    /// The whole picture, while the lens changes it.
    canvas: Spare,
    /// The room before any sheet is in it, where one shows it.
    bare: Spare,
    tally: Tally,
    /// The two places, while one turns into the other.
    both: [Option<Canvas>; 2],
    arrows: Option<Canvas>,
    /// The window as it stood, which its pieces are cut from, and its size
    /// in window pixels.
    still: Option<(Picture, (f32, f32))>,
    /// Those still on their way.
    parcels: Parcels,
    pages: HashMap<Key, Leaf>,
    names: HashMap<Key, Leaf>,
    /// Those of sheets that were pointed at, for the size they show at.
    heads: HashMap<Key, (Picture, Heading)>,
    /// The pages on the tiles of the wall.
    thumbs: HashMap<Key, Thumb>,
    /// What is on the slips of the list.
    slips: HashMap<Key, Slip>,
    /// Those of the list and then those of the stack.
    slabs: Vec<Mesh>,
    cube: Mesh,
    tray: Mesh,
    ball: Mesh,
    wave: Mesh,
}

impl Painter {
    /// Needs the area's context current.
    pub(super) fn new() -> Result<Self, String> {
        let gl = Gl::load()?;
        gl.tell();
        let full = include_str!("full.vert");
        let sheet = include_str!("sheet.vert");
        let (points, order) = arrows::solid();
        let (cube_points, cube_order) = cubes::solid();
        let cube = gl.mesh(&cube_points, &cube_order, &[3, 3])?;
        let mut slabs = Vec::new();
        for (points, order) in [&slabs::LIST, &slabs::STACK].into_iter().flat_map(slabs::solids) {
            slabs.push(gl.mesh(&points, &order, &[3, 3])?);
        }
        let [tray, ball, wave] = [lamp::tray(), lamp::ball(), waves::solid()].map(|(points, order)| gl.mesh(&points, &order, &[3, 3]));
        Ok(Self {
            sheet: gl.program(sheet, include_str!("sheet.frag"))?,
            shadow: gl.program(sheet, include_str!("shadow.frag"))?,
            rooms: Vec::new(),
            turn: gl.program(full, include_str!("turn.frag"))?,
            lens: gl.program(full, include_str!("lens.frag"))?,
            arrow: gl.program(include_str!("arrow.vert"), include_str!("arrow.frag"))?,
            control: gl.program(full, include_str!("control.frag"))?,
            grid: gl.grid(28)?,
            solid: gl.mesh(&points, &order, &[3, 3])?,
            gl,
            canvas: Spare::default(),
            bare: Spare::default(),
            tally: Tally::default(),
            both: [None, None],
            arrows: None,
            still: None,
            parcels: Parcels::default(),
            pages: HashMap::new(),
            names: HashMap::new(),
            heads: HashMap::new(),
            thumbs: HashMap::new(),
            slips: HashMap::new(),
            slabs,
            cube,
            tray: tray?,
            ball: ball?,
            wave: wave?,
        })
    }

    /// Leave the area so that one sees through it.
    pub(super) fn show_nothing(&self) {
        // SAFETY: plain calls on the current context.
        unsafe {
            self.gl.raw.disable(glow::SCISSOR_TEST);
            self.gl.raw.clear_color(0.0, 0.0, 0.0, 0.0);
            self.gl.raw.clear(glow::COLOR_BUFFER_BIT);
        }
    }

    pub(super) fn drop_still(&mut self) {
        if let Some((old, _)) = self.still.take() {
            self.gl.drop_picture(old);
        }
    }

    /// Put `texture` on `key`'s sheet, now.
    pub(super) fn set_page(&mut self, key: Key, texture: &gdk::Texture) -> Result<(), String> {
        self.call_back(key);
        let page = self.gl.upload(texture)?;
        turn_leaf(&self.gl, &mut self.pages, key, page, false);
        Ok(())
    }

    /// The same for the strip that says which message it is, always with the
    /// next frame, and with `fade` over the last one.
    pub(super) fn set_name(&mut self, key: Key, texture: &gdk::Texture, fade: bool) -> Result<(), String> {
        let name = self.gl.upload(texture)?;
        turn_leaf(&self.gl, &mut self.names, key, name, fade);
        Ok(())
    }

    pub(super) fn set_head(&mut self, key: Key, texture: &gdk::Texture, room: Heading) -> Result<(), String> {
        let picture = self.gl.upload(texture)?;
        if let Some((old, _)) = self.heads.insert(key, (picture, room)) {
            self.gl.drop_picture(old);
        }
        Ok(())
    }

    /// The headings are set again when they are next asked for.
    pub(super) fn drop_heads(&mut self) {
        for (_, (picture, _)) in self.heads.drain() {
            self.gl.drop_picture(picture);
        }
    }

    pub(super) fn has_head(&self, key: Key, room: &Heading) -> bool {
        self.heads.get(&key).is_some_and(|(_, r)| r == room)
    }

    /// Get `place` ready, a part of it at a time. Whether it is.
    pub(super) fn furnish(&mut self, place: Place, made: Option<&Made>, moment: Moment) -> Result<bool, String> {
        let at = match self.rooms.iter().position(|r| r.place == place) {
            Some(at) => at,
            None => {
                self.rooms.push(Room::new(&self.gl, place, made)?);
                self.rooms.len() - 1
            }
        };
        self.rooms[at].ready_next(&self.gl, moment)
    }

    /// What `place` has become now that it is ready, by which it goes from
    /// here on.
    pub(super) fn turned_out(&mut self, place: Place) -> Place {
        let Some(at) = self.rooms.iter().position(|r| r.place == place) else { return place };
        let is = self.rooms[at].turned_out();
        if is != place && self.has_room(is) {
            self.rooms.swap_remove(at).close(&self.gl);
        } else {
            self.rooms[at].place = is;
        }
        is
    }

    pub(super) fn has_room(&self, place: Place) -> bool {
        self.rooms.iter().any(|r| r.place == place)
    }

    /// Whether `place` is a picture that stays as it is.
    pub(super) fn stands_still(&self, place: Place, moment: Moment) -> bool {
        self.rooms.iter().any(|r| r.place == place && r.stands_still(moment))
    }

    /// How many pictures of `place` there are a second.
    pub(super) fn pace(&self, place: Place, moment: Moment) -> Pace {
        self.rooms.iter().find(|r| r.place == place).map_or(Pace::default(), |r| r.pace(moment))
    }

    /// Clear every place off the card but this one.
    pub(super) fn keep_room(&mut self, place: Place) {
        while let Some(at) = self.rooms.iter().position(|r| r.place != place) {
            self.rooms.swap_remove(at).close(&self.gl);
        }
    }

    /// Let the pages that change go on changing. Whether any still does.
    pub(super) fn turn_pages(&mut self, ms: f32) -> bool {
        let mut turning = false;
        for leaf in self.pages.values_mut().chain(self.names.values_mut()).filter(|l| l.turned < 1.0) {
            leaf.turned = (leaf.turned + ms / TURN_PAGE_MS).min(1.0);
            turning = true;
            if leaf.turned >= 1.0 {
                if let Some(was) = leaf.was.take() {
                    self.gl.drop_picture(was);
                }
            }
        }
        turning
    }

    /// Whether it has a page, or is about to.
    pub(super) fn has_page(&self, key: Key) -> bool {
        self.pages.contains_key(&key) || self.awaits(key)
    }

    /// Whether it has one by now.
    pub(super) fn shows_page(&self, key: Key) -> bool {
        self.pages.contains_key(&key)
    }

    pub(super) fn has_name(&self, key: Key) -> bool {
        self.names.contains_key(&key)
    }

    pub(super) fn keep_pages(&mut self, keep: impl Fn(Key) -> bool) {
        self.leave_out(|what| !matches!(what, What::Page(key, _) if !keep(key)));
        let gl = &self.gl;
        for leaves in [&mut self.pages, &mut self.names] {
            leaves.retain(|key, leaf| {
                let stays = keep(*key);
                if !stays {
                    gl.drop_picture(leaf.page);
                    if let Some(was) = leaf.was.take() {
                        gl.drop_picture(was);
                    }
                }
                stays
            });
        }
        self.heads.retain(|key, (picture, _)| {
            let stays = keep(*key);
            if !stays {
                gl.drop_picture(*picture);
            }
            stays
        });
    }

    /// Give everything on the card back.
    pub(super) fn close(mut self) {
        self.drop_still();
        self.leave_out(|_| false);
        self.keep_pages(|_| false);
        self.keep_thumbs(|_| false);
        self.keep_slips(|_| false);
        self.drop_both();
        self.canvas.drop(&self.gl);
        self.bare.drop(&self.gl);
        if let Some(canvas) = self.arrows.take() {
            self.gl.drop_canvas(canvas);
        }
        for program in [self.sheet, self.shadow, self.turn, self.lens, self.arrow, self.control] {
            self.gl.drop_program(program);
        }
        for room in self.rooms {
            room.close(&self.gl);
        }
        self.gl.drop_mesh(self.grid);
        self.gl.drop_mesh(self.solid);
        for mesh in [self.cube, self.tray, self.ball, self.wave].into_iter().chain(self.slabs) {
            self.gl.drop_mesh(mesh);
        }
    }

    fn drop_both(&mut self) {
        for canvas in self.both.iter_mut().filter_map(Option::take) {
            self.gl.drop_canvas(canvas);
        }
    }

    /// Draw a frame. `onto_window` binds the area's own buffer. That is drawn
    /// on right away unless the lens is to bend the picture, which it does only
    /// on the way in and out.
    pub(super) fn draw(&mut self, view: &View, onto_window: impl Fn()) -> Result<(), String> {
        let (w, h) = view.size;
        if w < 1 || h < 1 {
            return Ok(());
        }
        let scale = w as f32 / view.layout.width;
        if view.arrows.max(view.cubed).max(view.kept) > 0.0 {
            self.draw_arrows(view, scale)?;
        }
        // SAFETY: plain state on the current context.
        unsafe {
            let raw = &self.gl.raw;
            raw.disable(glow::DEPTH_TEST);
            raw.disable(glow::CULL_FACE);
            raw.disable(glow::SCISSOR_TEST);
            raw.disable(glow::BLEND);
        }
        let (was, place) = view.scene.places();
        let wave = view.scene.wave(view.layout);
        let moment = Moment {
            size: view.size,
            time: view.scene.time(),
            travel: view.scene.travel,
            rush: view.scene.rush(),
            hues: view.look.hues(),
            wants: view.wants,
        };
        for room in self.rooms.iter_mut().filter(|r| r.place == place || (wave.is_some() && r.place == was)) {
            room.take(&self.gl, moment)?;
        }
        if wave.is_some() {
            for (at, place) in [was, place].into_iter().enumerate() {
                fit(&self.gl, &mut self.both[at], w, h, 0)?;
                if let Some(canvas) = &self.both[at] {
                    self.gl.onto(canvas);
                    self.draw_room(view, place);
                }
            }
        } else {
            self.drop_both();
        }
        let lens = Lens::of(view);
        if lens.bends() {
            let canvas = self.canvas.want(&self.gl, view.size)?;
            self.gl.onto(canvas);
        } else {
            self.canvas.rest(&self.gl);
            onto_window();
            // SAFETY: as above.
            unsafe { self.gl.raw.viewport(0, 0, w, h) };
        }
        self.gl.solid(true);
        match &wave {
            Some(wave) => self.draw_turn(view, wave),
            None => self.draw_room(view, place),
        }
        let aside = self.put_aside(view);
        // SAFETY: as above.
        unsafe {
            self.gl.raw.enable(glow::BLEND);
            self.gl.raw.blend_func(glow::ONE, glow::ONE_MINUS_SRC_ALPHA);
        }
        self.draw_sheets(view);
        if view.arrows.max(view.cubed).max(view.kept) > 0.0 {
            self.lay_arrows(view);
        }
        // SAFETY: as above.
        unsafe { self.gl.raw.disable(glow::BLEND) };
        self.gl.solid(false);
        if lens.bends() {
            onto_window();
            // SAFETY: as above.
            unsafe { self.gl.raw.viewport(0, 0, w, h) };
            self.draw_lens(view, &lens);
        }
        aside
    }

    /// Everything that is in the room, the farthest first.
    fn draw_sheets(&self, view: &View) {
        for (from, piece) in view.scene.placed_pieces(view.layout) {
            let from = self.cut(&from);
            self.draw_sheet(view, &piece, &Dress { from, ..Dress::default() });
        }
        if let Some(reel) = view.reel {
            self.draw_reel(view, reel);
        }
        if let Some(wall) = view.wall {
            self.draw_tiles(view, wall);
        }
        let stack = if view.wall.is_some() || view.reel.is_some() { Vec::new() } else { view.scene.placed(view.layout) };
        for (sheet, placed) in stack {
            let leaf = self.pages.get(&sheet.key);
            let dress = Dress {
                page: leaf.map(|l| &l.page),
                was: leaf.and_then(|l| l.was.as_ref()),
                turned: leaf.map_or(1.0, |l| l.turned),
                name: self.names.get(&sheet.key),
                // In front it says so itself.
                named: smooth(0.08, 0.62, sheet.slot + view.layout.back),
                head: self.heads.get(&sheet.key).map(|(p, _)| p),
                headed: smooth(0.05, 0.55, lift::come(sheet)),
                paper: true,
                from: sheet.origin.and_then(|r| self.cut(&r)),
                glass: 1.0,
                ..Dress::default()
            };
            self.draw_whole(view, &placed, &dress);
        }
        if let Some(placed) = view.scene.placed_desk(view.layout) {
            let dress = Dress {
                page: self.pages.get(&DESK).map(|l| &l.page),
                turned: 1.0,
                paper: true,
                ..Dress::default()
            };
            self.draw_whole(view, &placed, &dress);
        }
    }

    /// Where `rect` is in the window's still, as the shader reads it: the
    /// corner and size in 0..1, and the size in window pixels.
    fn cut(&self, rect: &Rect) -> Option<([f32; 4], (f32, f32))> {
        let (_, (w, h)) = self.still.as_ref()?;
        Some(([rect.x / w, rect.y / h, rect.w / w, rect.h / h], (rect.w, rect.h)))
    }

    fn room_of<'a>(&'a self, view: &View, program: &'a Program) -> Uniforms<'a> {
        let u = self.gl.use_program(program);
        u.v4("uRoom", [view.layout.width, view.layout.height, EYE, 0.0])
            .v2("uVanish", view.layout.vanish.0, view.layout.vanish.1);
        u
    }

    fn draw_room(&self, view: &View, place: Place) {
        let Some(room) = self.rooms.iter().find(|r| r.place == place) else { return };
        let u = self.room_of(view, &room.program);
        u.v4("uPart", [0.0, 0.0, 1.0, 1.0])
            .v3("uGround", view.look.ground)
            .v3("uDark", place.air())
            .f("uDim", view.scene.dim())
            .f("uRush", view.scene.surge());
        room.show(&u);
        self.gl.draw(&self.grid);
    }

    /// Both places at once, the wave between them.
    fn draw_turn(&self, view: &View, wave: &Wave) {
        let [was, now] = &self.both;
        let u = self.room_of(view, &self.turn);
        u.v4("uPart", [0.0, 0.0, 1.0, 1.0])
            .picture("uWas", 0, was.as_ref().map(|c| &c.picture))
            .picture("uNow", 1, now.as_ref().map(|c| &c.picture))
            .v2("uFrom", wave.from.0, wave.from.1)
            .f("uReach", wave.reach)
            .f("uFront", wave.front)
            .f("uTurned", wave.turned);
        palette(&u, view.look);
        self.gl.draw(&self.grid);
    }

    fn stand(u: &Uniforms, rect: &Rect, pose: &Pose, z: f32, pad: f32) {
        u.v4("uRect", [rect.x, rect.y, rect.w, rect.h])
            .f("uZ", z)
            .v3("uRot", [pose.tilt, pose.turn, pose.roll])
            .v3("uBend", [pose.bend, 0.0, 0.0])
            .f("uPad", pad)
            .f("uAlpha", pose.alpha);
    }

    fn draw_shadow(&self, view: &View, placed: &Placed, low: f32) {
        if self.tally.on.get() {
            return;
        }
        let pose = &placed.pose;
        // Lying in the window it throws none; it has to come off it first.
        let lifted = placed.paper.max((pose.z.abs() / 60.0).min(1.0));
        if lifted <= 0.0 {
            return;
        }
        let soft = 34.0 - 20.0 * low;
        let mut under = placed.rect;
        under.y += 16.0 - 10.0 * low;
        let u = self.room_of(view, &self.shadow);
        Self::stand(&u, &under, pose, pose.z - 6.0, soft * 1.5);
        u.f("uSoft", soft).f("uLifted", lifted).f("uAlpha", (0.46 - 0.12 * low) * pose.alpha * lifted);
        self.gl.draw(&self.grid);
    }

    /// A sheet with its shadow.
    fn draw_whole(&self, view: &View, placed: &Placed, dress: &Dress) {
        self.draw_shadow(view, placed, dress.low);
        self.draw_sheet(view, placed, dress);
    }

    fn draw_sheet(&self, view: &View, placed: &Placed, dress: &Dress) {
        let pose = &placed.pose;
        let see = (GLASS * dress.glass * pose.fog).max(dress.see) * placed.paper;
        if self.tally.on.get() {
            if see > 0.0 && pose.alpha > 0.0 {
                self.tally.add(glass::covers(view.layout, &placed.rect, pose));
            }
            return;
        }
        let still = self.still.as_ref().map(|(p, _)| p).filter(|_| dress.from.is_some());
        let lying = pose.z == 0.0 && pose.tilt == 0.0 && placed.paper == 0.0;
        let radius = if lying { 0.0 } else { (dress.radius() * placed.paper).max(0.5) };
        let u = self.room_of(view, &self.sheet);
        Self::stand(&u, &placed.rect, pose, pose.z, if lying { 0.0 } else { 2.0 });
        let (uv, size) = dress.from.unwrap_or(([0.0; 4], (1.0, 1.0)));
        let (page, was, turned) = (dress.page, dress.was, dress.turned);
        let name = dress.name.map(|n| &n.page);
        let size_of = |p: Option<&Picture>| p.map_or((1.0, 1.0), |p| (p.width as f32, p.height as f32));
        let ((pw, ph), (ww, wh), (nw, nh)) = (size_of(page), size_of(was), size_of(name));
        let (hw, hh) = size_of(dress.head);
        let ease = |t: f32| t * t * (3.0 - 2.0 * t);
        let has = |p: Option<&Picture>| f32::from(u8::from(p.is_some()));
        let (was_in, place) = view.scene.places();
        let come = view.scene.wave(view.layout).map_or(1.0, |wave| {
            let (x, y) = facing(view.layout, placed);
            wave.air(x, y)
        });
        let air: Rgb = std::array::from_fn(|c| was_in.air()[c] + (place.air()[c] - was_in.air()[c]) * come);
        u.picture("uFrom", 0, still)
            .picture("uPage", 1, page)
            .picture("uWas", 2, was)
            .picture("uName", 3, name)
            .picture("uNameWas", 6, dress.name.and_then(|n| n.was.as_ref()))
            .f("uNameTurn", dress.name.map_or(1.0, |n| ease(n.turned)))
            .v4("uFromUv", uv)
            .v2("uFromSize", size.0, size.1)
            .v2("uPageSize", pw, ph)
            .v2("uWasSize", ww, wh)
            .v2("uNameSize", nw, nh)
            .v4("uHas", [has(still), has(page), has(was), has(name)])
            .f("uTurn", ease(turned))
            .f("uNamed", dress.named)
            .picture("uHead", 4, dress.head)
            .v2("uHeadSize", hw, hh)
            .f("uHeaded", dress.headed * has(dress.head))
            .f("uMix", placed.paper)
            .v3("uPaper", if dress.paper { view.look.paper } else { view.look.ground })
            .f("uRadius", radius)
            .f("uBlur", pose.blur)
            .v4("uFog", [air[0], air[1], air[2], pose.fog * (1.0 - 0.12 * dress.glass)])
            .picture("uBare", 5, self.bare.canvas.as_ref().map(|c| &c.picture))
            .f("uSee", see)
            // None on the front sheet, or it would show beside the live
            // message laid over it.
            .f("uGrain", 0.022 * placed.paper * (pose.z.abs() / 60.0).min(1.0))
            .f("uBehind", (pose.z.abs() / 60.0).min(1.0));
        self.gl.draw(&self.grid);
    }

    /// The arrows, the cubes, the slabs, the switch and the waves on a canvas
    /// of their own, one above the other, where their edges can be smoothed.
    fn draw_arrows(&mut self, view: &View, scale: f32) -> Result<(), String> {
        let side = (view.layout.deeper.w * scale).round().max(8.0) as i32;
        fit(&self.gl, &mut self.arrows, side, side * ROWS, 4)?;
        let Some(canvas) = &self.arrows else { return Ok(()) };
        self.gl.onto(canvas);
        // SAFETY: plain state on the current context.
        unsafe {
            self.gl.raw.enable(glow::DEPTH_TEST);
            self.gl.raw.disable(glow::BLEND);
        }
        for (shift, Arrow { stance, usable }, y) in [(0.0, view.deeper, 6 * side), (3.0, view.nearer, 5 * side)] {
            // SAFETY: as above.
            unsafe { self.gl.raw.viewport(0, y, side, side) };
            let u = self.gl.use_program(&self.arrow);
            u.matrix("uMatrix", &stance.matrix)
                .matrix("uTurn", &stance.turn)
                .v4("uPoke", stance.poke)
                .f("uPhase", stance.phase)
                .f("uTime", view.scene.time())
                .f("uShift", shift)
                .f("uLevel", stance.level)
                .f("uPressed", stance.pressed)
                .f("uUsable", usable)
                .v4("uAt", [0.0, 0.0, 0.0, 1.0]);
            palette(&u, view.look);
            self.gl.draw(&self.solid);
        }
        // SAFETY: as above.
        unsafe { self.gl.raw.viewport(0, 4 * side, side, side) };
        let u = self.gl.use_program(&self.arrow);
        u.f("uTime", view.scene.time()).f("uShift", 5.0).f("uPressed", 0.0).f("uUsable", 1.0).v4("uPoke", [0.0; 4]);
        palette(&u, view.look);
        for held in (0..9).map(|i| view.cubes.held(i)) {
            u.matrix("uMatrix", &held.matrix).matrix("uTurn", &held.turn).v4("uAt", held.at).f("uLevel", held.level);
            self.gl.draw(&self.cube);
        }
        let (list, stack) = self.slabs.split_at(4);
        for (set, meshes, shift, y) in [(view.slabs, list, 4.0, 3 * side), (view.sheaf, stack, 6.0, 2 * side)] {
            // SAFETY: as above.
            unsafe { self.gl.raw.viewport(0, y, side, side) };
            u.f("uShift", shift);
            for (i, mesh) in meshes.iter().enumerate() {
                let held = set.held(i);
                u.matrix("uMatrix", &held.matrix).matrix("uTurn", &held.turn).v4("uAt", held.at).f("uLevel", held.level);
                self.gl.draw(mesh);
            }
        }
        // SAFETY: as above.
        unsafe { self.gl.raw.viewport(0, side, side, side) };
        let LampLook { stance, ball, ball_turn, dusk } = view.lamp;
        u.f("uShift", 1.0)
            .f("uLevel", stance.level)
            .f("uPressed", stance.pressed)
            .f("uDusk", dusk)
            .f("uPhase", stance.phase)
            .v4("uAt", [0.0, 0.0, 0.0, 1.0]);
        let [x, y, height, wave] = stance.poke;
        u.i("uKind", 1).matrix("uMatrix", &stance.matrix).matrix("uTurn", &stance.turn).v4("uPoke", [x, y, 0.4 * height, 0.4 * wave]);
        self.gl.draw(&self.tray);
        u.i("uKind", 2).matrix("uMatrix", &ball).matrix("uTurn", &ball_turn).v4("uPoke", [0.0; 4]);
        self.gl.draw(&self.ball);
        // SAFETY: as above.
        unsafe { self.gl.raw.viewport(0, 0, side, side) };
        u.i("uKind", 0).f("uShift", 2.0).f("uPressed", view.waves.pressed()).v4("uPoke", [0.0; 4]);
        for held in (0..3).map(|i| view.waves.held(i)) {
            u.matrix("uMatrix", &held.matrix).matrix("uTurn", &held.turn).v4("uAt", held.at).f("uLevel", held.level).v2("uSwell", held.swell.0, held.swell.1);
            self.gl.draw(&self.wave);
        }
        // Nothing else has one.
        u.v2("uSwell", 0.0, 0.0);
        self.gl.settle(canvas);
        Ok(())
    }

    fn lay_arrows(&self, view: &View) {
        let Some(canvas) = &self.arrows else { return };
        let (w, h) = (view.layout.width, view.layout.height);
        let hue = view.look.colors[0];
        // The sun gives light of its own.
        let (lamp, sun) = (&view.lamp, 1.0 - view.lamp.dusk);
        let shine: Rgb = [0.62 + 0.38 * sun, 0.68 - 0.04 * sun, 1.0 - 0.72 * sun];
        // Their places in the layout, and which row of the canvas each is in.
        // The lower arrow is the last: on its way it goes by before the others.
        for (i, level, shown, y, hue) in [
            (0, view.deeper.stance.level, view.arrows, 6.0, hue),
            (2, view.slabs.level(), view.cubed, 3.0, hue),
            (3, view.sheaf.level(), view.cubed, 2.0, hue),
            (4, view.cubes.level(), view.cubed, 4.0, hue),
            (5, lamp.stance.level.max(0.55 * sun), view.kept, 1.0, shine),
            (6, view.waves.level(), view.kept, 0.0, hue),
            (1, view.nearer.stance.level, view.arrows, 5.0, hue),
        ] {
            let (mut rect, bend) = (view.layout.controls()[i], view.bends[i]);
            if shown <= 0.0 || rect.w < 1.0 {
                continue;
            }
            // Leaning it needs more room than it has.
            let more = if bend == Bend::default() { 1.0 } else { 1.5 };
            let grow = 0.5 * (more - 1.0) * rect.w;
            rect = Rect::new(rect.x - grow, rect.y - grow, rect.w * more, rect.h * more);
            let u = self.room_of(view, &self.control);
            let (s, c) = bend.roll.sin_cos();
            u.f("uMore", more).v4("uBent", [c, s, bend.wide, bend.high]);
            u.v4("uPart", [rect.x / w, 1.0 - (rect.y + rect.h) / h, rect.w / w, rect.h / h])
                .picture("uArrows", 0, Some(&canvas.picture))
                .v4("uCrop", [0.0, y / ROWS as f32, 1.0, 1.0 / ROWS as f32])
                .f("uAlpha", shown)
                .v3("uHue", hue)
                .f("uLevel", level);
            self.gl.draw(&self.grid);
        }
    }

    fn draw_lens(&self, view: &View, lens: &Lens) {
        let Some(canvas) = &self.canvas.canvas else { return };
        let u = self.room_of(view, &self.lens);
        u.v4("uPart", [0.0, 0.0, 1.0, 1.0])
            .picture("uScene", 0, Some(&canvas.picture))
            .v2("uCenter", lens.center.0, lens.center.1)
            .f("uSplit", lens.split)
            .v3("uRing", lens.ring)
            .i("uTaps", view.look.weights.len() as i32)
            .v3s("uWeights", &view.look.weights);
        palette(&u, view.look);
        self.gl.draw(&self.grid);
    }
}

/// How the last pass bends the picture.
struct Lens {
    center: (f32, f32),
    split: f32,
    /// See `Scene::ring`.
    ring: [f32; 3],
}

impl Lens {
    fn of(view: &View) -> Self {
        let paper = view.layout.paper;
        let center = (paper.x + paper.w / 2.0, paper.y + paper.h * 0.42);
        let reach = [0.0, view.layout.width]
            .iter()
            .flat_map(|x| [0.0, view.layout.height].map(|y| (x - center.0).hypot(y - center.1)))
            .fold(0.0, f32::max);
        Self { center, split: view.scene.split(), ring: view.scene.ring(reach) }
    }

    /// Whether it changes anything.
    fn bends(&self) -> bool {
        self.split >= 0.01 || self.ring[2] >= 0.001
    }
}

/// The point of the window a sheet counts as standing at: on its upper part,
/// which the ones before it leave to see.
fn facing(layout: &Layout, placed: &Placed) -> (f32, f32) {
    let rect = layout.project_rect(&placed.rect, placed.pose.z);
    (rect.x + rect.w / 2.0, rect.y + rect.h * 0.2)
}

fn palette(u: &Uniforms, look: &Look) {
    u.i("uCount", look.colors.len() as i32).v3s("uColors", &look.colors);
}

#[cfg(test)]
mod tests {
    use super::*;

    /// With no split the lens gives the picture back as it was.
    #[test]
    fn the_lens_colors_add_up_to_white() {
        let one = vec![[0.9, 0.1, 0.1]];
        let many = vec![[0.9, 0.1, 0.1], [0.2, 0.5, 0.9], [0.1, 0.1, 0.1]];
        for colors in [one, many] {
            let taps = weights(&colors);
            assert!(taps.len() >= 2);
            for c in 0..3 {
                let sum: f32 = taps.iter().map(|t| t[c]).sum();
                assert!((sum - 1.0).abs() < 1e-5);
            }
        }
    }

    #[test]
    fn no_more_colors_than_the_shaders_take() {
        let accounts: Vec<(u32, gdk::RGBA)> =
            (0..12).map(|i| (i, gdk::RGBA::new(i as f32 / 12.0, 0.5, 0.5, 1.0))).collect();
        let look = Look::new(&gdk::RGBA::WHITE, &gdk::RGBA::WHITE, &accounts);
        assert_eq!((look.colors.len(), look.weights.len()), (MOST, MOST));
        let none = Look::new(&gdk::RGBA::WHITE, &gdk::RGBA::WHITE, &[]);
        assert_eq!(none.colors, vec![NO_ACCOUNT]);
    }
}
