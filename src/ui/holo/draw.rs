//! One frame of Holo Mode, on the card: the room, the window's
//! pieces and the sheets in it, the two arrows, and the lens it is all
//! seen through.

use std::collections::HashMap;

use glow::HasContext;
use gtk::gdk;

use super::arrows;
use super::cubes::{self, Cubes};
use super::camera::{smooth, Layout, Pose, Rect, BORDER, EYE, RADIUS};
use super::gl::{Canvas, Gl, Mesh, Picture, Program, Uniforms};
use super::lamp::{self, LampLook};
use super::lift::{self, Heading};
use super::live::{fit, Built, Moment};
use super::place::{Place, Room};
use super::scene::{Key, Placed, Scene, Wave};
use super::sway::Stance;

mod tiles;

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
    of_account: HashMap<u32, Rgb>,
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
            of_account: accounts.iter().map(|(id, c)| (*id, rgb(c))).collect(),
        }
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

    fn account(&self, id: u32) -> Rgb {
        self.of_account.get(&id).copied().unwrap_or(self.colors[0])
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

pub(super) struct View<'a> {
    pub(super) layout: &'a Layout,
    pub(super) scene: &'a Scene,
    /// The buffer, in its own pixels.
    pub(super) size: (i32, i32),
    pub(super) look: &'a Look,
    /// The account the message being written goes out from.
    pub(super) desk_account: u32,
    pub(super) deeper: Arrow,
    pub(super) nearer: Arrow,
    /// How far the arrows have come up, and the cubes under them.
    pub(super) arrows: f32,
    pub(super) cubed: f32,
    pub(super) cubes: &'a Cubes,
    pub(super) lamp: LampLook,
    /// The wall of all messages, as far as it is up.
    pub(super) wall: Option<WallView<'a>>,
}

/// A page on the card, and the one it takes the place of while that fades.
struct Leaf {
    page: Picture,
    was: Option<Picture>,
    turned: f32,
}

/// How long a page takes to give way to a truer one.
const TURN_PAGE_MS: f32 = 190.0;

/// How much of a sheet's glow a passing wave brings up.
const ANSWER: f32 = 0.8;

/// What a sheet has on it.
#[derive(Clone, Copy, Default)]
struct Dress<'a> {
    page: Option<&'a Picture>,
    /// What it had before, and how much of the new one shows.
    was: Option<&'a Picture>,
    turned: f32,
    /// The strip that says which message it is, and how much of that shows.
    name: Option<&'a Picture>,
    named: f32,
    /// The heading it has while pulled up, and how much of that shows.
    head: Option<&'a Picture>,
    headed: f32,
    /// Its account's color, or none for a piece of the window.
    edge: Option<Rgb>,
    glow: f32,
    /// How much finer its line and corners are, for a sheet smaller than the
    /// paper: 0 as on that, toward 1.
    small: f32,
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
    halo: Program,
    /// Where the stack stands, and while that changes where it stood.
    rooms: Vec<Room>,
    turn: Program,
    lens: Program,
    arrow: Program,
    control: Program,
    grid: Mesh,
    solid: Mesh,
    canvas: Option<Canvas>,
    /// The two places, while one turns into the other.
    both: [Option<Canvas>; 2],
    arrows: Option<Canvas>,
    /// The window as it stood, which its pieces are cut from, and its size
    /// in window pixels.
    still: Option<(Picture, (f32, f32))>,
    pages: HashMap<Key, Leaf>,
    names: HashMap<Key, Picture>,
    /// Those of sheets that were pointed at, for the size they show at.
    heads: HashMap<Key, (Picture, Heading)>,
    /// The pages on the tiles of the wall.
    thumbs: HashMap<Key, Thumb>,
    cube: Mesh,
    tray: Mesh,
    ball: Mesh,
}

impl Painter {
    /// Needs the area's context current.
    pub(super) fn new() -> Result<Self, String> {
        let gl = Gl::load()?;
        let full = include_str!("full.vert");
        let sheet = include_str!("sheet.vert");
        let (points, order) = arrows::solid();
        let (cube_points, cube_order) = cubes::solid();
        let cube = gl.mesh(&cube_points, &cube_order, &[3, 3])?;
        let [tray, ball] = [lamp::tray(), lamp::ball()].map(|(points, order)| gl.mesh(&points, &order, &[3, 3]));
        Ok(Self {
            sheet: gl.program(sheet, include_str!("sheet.frag"))?,
            shadow: gl.program(sheet, include_str!("shadow.frag"))?,
            halo: gl.program(sheet, include_str!("halo.frag"))?,
            rooms: Vec::new(),
            turn: gl.program(full, include_str!("turn.frag"))?,
            lens: gl.program(full, include_str!("lens.frag"))?,
            arrow: gl.program(include_str!("arrow.vert"), include_str!("arrow.frag"))?,
            control: gl.program(full, include_str!("control.frag"))?,
            grid: gl.grid(28)?,
            solid: gl.mesh(&points, &order, &[3, 3])?,
            gl,
            canvas: None,
            both: [None, None],
            arrows: None,
            still: None,
            pages: HashMap::new(),
            names: HashMap::new(),
            heads: HashMap::new(),
            thumbs: HashMap::new(),
            cube,
            tray: tray?,
            ball: ball?,
        })
    }

    pub(super) fn set_still(&mut self, texture: &gdk::Texture, size: (f32, f32)) -> Result<(), String> {
        let picture = self.gl.upload(texture)?;
        if let Some((old, _)) = self.still.replace((picture, size)) {
            self.gl.drop_picture(old);
        }
        Ok(())
    }

    pub(super) fn drop_still(&mut self) {
        if let Some((old, _)) = self.still.take() {
            self.gl.drop_picture(old);
        }
    }

    /// Put `texture` on `key`'s sheet: at once, or with `fade` over what is
    /// on it now.
    pub(super) fn set_page(&mut self, key: Key, texture: &gdk::Texture, fade: bool) -> Result<(), String> {
        let page = self.gl.upload(texture)?;
        let mut was = None;
        if let Some(old) = self.pages.remove(&key) {
            let mut gone = vec![old.was];
            if fade { was = Some(old.page) } else { gone.push(Some(old.page)) }
            for picture in gone.into_iter().flatten() {
                self.gl.drop_picture(picture);
            }
        }
        let turned = if was.is_some() { 0.0 } else { 1.0 };
        self.pages.insert(key, Leaf { page, was, turned });
        Ok(())
    }

    pub(super) fn set_name(&mut self, key: Key, texture: &gdk::Texture) -> Result<(), String> {
        let picture = self.gl.upload(texture)?;
        if let Some(old) = self.names.insert(key, picture) {
            self.gl.drop_picture(old);
        }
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
    pub(super) fn furnish(&mut self, place: Place, built: Option<&Built>, moment: Moment) -> Result<bool, String> {
        let at = match self.rooms.iter().position(|r| r.place == place) {
            Some(at) => at,
            None => {
                self.rooms.push(Room::new(&self.gl, place, built)?);
                self.rooms.len() - 1
            }
        };
        self.rooms[at].ready_next(&self.gl, moment)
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
        for leaf in self.pages.values_mut().filter(|l| l.turned < 1.0) {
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

    pub(super) fn has_page(&self, key: Key) -> bool {
        self.pages.contains_key(&key)
    }

    pub(super) fn has_name(&self, key: Key) -> bool {
        self.names.contains_key(&key)
    }

    pub(super) fn keep_pages(&mut self, keep: impl Fn(Key) -> bool) {
        let gl = &self.gl;
        self.pages.retain(|key, leaf| {
            let stays = keep(*key);
            if !stays {
                gl.drop_picture(leaf.page);
                if let Some(was) = leaf.was.take() {
                    gl.drop_picture(was);
                }
            }
            stays
        });
        self.names.retain(|key, picture| {
            let stays = keep(*key);
            if !stays {
                gl.drop_picture(*picture);
            }
            stays
        });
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
        self.keep_pages(|_| false);
        self.keep_thumbs(|_| false);
        self.drop_both();
        for canvas in [self.canvas.take(), self.arrows.take()].into_iter().flatten() {
            self.gl.drop_canvas(canvas);
        }
        for program in [self.sheet, self.shadow, self.halo, self.turn, self.lens, self.arrow, self.control] {
            self.gl.drop_program(program);
        }
        for room in self.rooms {
            room.close(&self.gl);
        }
        self.gl.drop_mesh(self.grid);
        self.gl.drop_mesh(self.solid);
        self.gl.drop_mesh(self.cube);
    }

    fn drop_both(&mut self) {
        for canvas in self.both.iter_mut().filter_map(Option::take) {
            self.gl.drop_canvas(canvas);
        }
    }

    /// Draw a frame. `onto_window` binds the area's own buffer for the last
    /// pass.
    pub(super) fn draw(&mut self, view: &View, onto_window: impl Fn()) -> Result<(), String> {
        let (w, h) = view.size;
        if w < 1 || h < 1 {
            return Ok(());
        }
        fit(&self.gl, &mut self.canvas, w, h, 0)?;
        let scale = w as f32 / view.layout.width;
        if view.arrows > 0.0 || view.cubed > 0.0 {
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
        let moment = Moment { size: view.size, time: view.scene.time() };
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
        let Some(canvas) = &self.canvas else { return Ok(()) };
        self.gl.onto(canvas);
        match &wave {
            Some(wave) => self.draw_turn(view, wave),
            None => self.draw_room(view, place),
        }
        // SAFETY: as above.
        unsafe {
            self.gl.raw.enable(glow::BLEND);
            self.gl.raw.blend_func(glow::ONE, glow::ONE_MINUS_SRC_ALPHA);
        }
        for (from, piece) in view.scene.placed_pieces(view.layout) {
            let from = self.cut(&from);
            self.draw_sheet(view, &piece, &Dress { from, ..Dress::default() });
        }
        if let Some(wall) = view.wall {
            self.draw_tiles(view, wall);
        }
        let stack = if view.wall.is_some() { Vec::new() } else { view.scene.placed(view.layout) };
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
                edge: Some(view.look.account(sheet.key.0)),
                glow: sheet.glow,
                from: sheet.origin.and_then(|r| self.cut(&r)),
                small: 0.0,
            };
            self.draw_whole(view, &placed, &dress);
        }
        if let Some(placed) = view.scene.placed_desk(view.layout) {
            let dress = Dress {
                page: self.pages.get(&DESK).map(|l| &l.page),
                turned: 1.0,
                edge: Some(view.look.account(view.desk_account)),
                glow: view.scene.desk_glow,
                ..Dress::default()
            };
            self.draw_whole(view, &placed, &dress);
        }
        if view.arrows > 0.0 || view.cubed > 0.0 {
            self.lay_arrows(view);
        }
        // SAFETY: as above.
        unsafe { self.gl.raw.disable(glow::BLEND) };
        onto_window();
        // SAFETY: as above.
        unsafe { self.gl.raw.viewport(0, 0, w, h) };
        self.draw_lens(view);
        Ok(())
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
            .f("uTime", view.scene.time())
            .f("uBackdrop", f32::from(u8::from(place.lives())))
            .f("uTravel", view.scene.travel)
            .f("uRush", view.scene.surge());
        palette(&u, view.look);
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

    fn draw_shadow(&self, view: &View, placed: &Placed) {
        let pose = &placed.pose;
        // Lying in the window it throws none; it has to come off it first.
        let lifted = placed.paper.max((pose.z.abs() / 60.0).min(1.0));
        if lifted <= 0.0 {
            return;
        }
        let soft = 34.0;
        let mut under = placed.rect;
        under.y += 16.0;
        let u = self.room_of(view, &self.shadow);
        Self::stand(&u, &under, pose, pose.z - 6.0, soft * 1.5);
        u.f("uSoft", soft).f("uLifted", lifted).f("uAlpha", 0.46 * pose.alpha * lifted);
        self.gl.draw(&self.grid);
    }

    /// A sheet with its shadow and its light.
    fn draw_whole(&self, view: &View, placed: &Placed, dress: &Dress) {
        self.draw_shadow(view, placed);
        // Its line answers the wave that turns one place into another.
        let answer = view.scene.wave(view.layout).map_or(0.0, |wave| {
            let (x, y) = facing(view.layout, placed);
            ANSWER * wave.lights(x, y)
        });
        let dress = &Dress { glow: dress.glow.max(answer), ..*dress };
        if let Some(hue) = dress.edge.filter(|_| placed.paper > 0.0) {
            let pose = &placed.pose;
            let u = self.room_of(view, &self.halo);
            Self::stand(&u, &placed.rect, pose, pose.z, 92.0);
            u.v3("uHue", hue)
                .f("uRadius", dress.radius())
                .f("uGlow", dress.glow)
                .f("uAlpha", pose.alpha * placed.paper * (1.0 - 0.75 * pose.fog * (1.0 - dress.glow)));
            self.gl.draw(&self.grid);
        }
        self.draw_sheet(view, placed, dress);
    }

    fn draw_sheet(&self, view: &View, placed: &Placed, dress: &Dress) {
        let pose = &placed.pose;
        let still = self.still.as_ref().map(|(p, _)| p).filter(|_| dress.from.is_some());
        let lying = pose.z == 0.0 && pose.tilt == 0.0 && placed.paper == 0.0;
        let radius = if lying { 0.0 } else { (dress.radius() * placed.paper).max(0.5) };
        let u = self.room_of(view, &self.sheet);
        Self::stand(&u, &placed.rect, pose, pose.z, if lying { 0.0 } else { 2.0 });
        let (uv, size) = dress.from.unwrap_or(([0.0; 4], (1.0, 1.0)));
        let (page, was, turned) = (dress.page, dress.was, dress.turned);
        let size_of = |p: Option<&Picture>| p.map_or((1.0, 1.0), |p| (p.width as f32, p.height as f32));
        let ((pw, ph), (ww, wh), (nw, nh)) = (size_of(page), size_of(was), size_of(dress.name));
        let (hw, hh) = size_of(dress.head);
        let has = |p: Option<&Picture>| f32::from(u8::from(p.is_some()));
        let edge = dress.edge.unwrap_or_default();
        let (was_in, place) = view.scene.places();
        let come = view.scene.wave(view.layout).map_or(1.0, |wave| {
            let (x, y) = facing(view.layout, placed);
            wave.air(x, y)
        });
        let air: Rgb = std::array::from_fn(|c| was_in.air()[c] + (place.air()[c] - was_in.air()[c]) * come);
        u.picture("uFrom", 0, still)
            .picture("uPage", 1, page)
            .picture("uWas", 2, was)
            .picture("uName", 3, dress.name)
            .v4("uFromUv", uv)
            .v2("uFromSize", size.0, size.1)
            .v2("uPageSize", pw, ph)
            .v2("uWasSize", ww, wh)
            .v2("uNameSize", nw, nh)
            .v4("uHas", [has(still), has(page), has(was), has(dress.name)])
            .f("uTurn", turned * turned * (3.0 - 2.0 * turned))
            .f("uNamed", dress.named)
            .picture("uHead", 4, dress.head)
            .v2("uHeadSize", hw, hh)
            .f("uHeaded", dress.headed * has(dress.head))
            .f("uMix", placed.paper)
            .v3("uPaper", if dress.edge.is_some() { view.look.paper } else { view.look.ground })
            .f("uRadius", radius)
            .f("uBlur", pose.blur)
            .v4("uFog", [air[0], air[1], air[2], pose.fog])
            .v4("uEdge", [edge[0], edge[1], edge[2], placed.paper])
            .f("uLine", BORDER * (1.0 - 0.5 * dress.small))
            // None on the front sheet, or it would show beside the live
            // message laid over it.
            .f("uGrain", 0.022 * placed.paper * (pose.z.abs() / 60.0).min(1.0))
            .f("uGlow", dress.glow);
        self.gl.draw(&self.grid);
    }

    /// The arrows, the cubes and the switch on a canvas of their own, one above the other, where
    /// their edges can be smoothed.
    fn draw_arrows(&mut self, view: &View, scale: f32) -> Result<(), String> {
        let side = (view.layout.deeper.w * scale).round().max(8.0) as i32;
        fit(&self.gl, &mut self.arrows, side, side * 4, 4)?;
        let Some(canvas) = &self.arrows else { return Ok(()) };
        self.gl.onto(canvas);
        // SAFETY: plain state on the current context.
        unsafe {
            self.gl.raw.enable(glow::DEPTH_TEST);
            self.gl.raw.disable(glow::BLEND);
        }
        for (shift, Arrow { stance, usable }, y) in [(0.0, view.deeper, 3 * side), (3.0, view.nearer, 2 * side)] {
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
        unsafe { self.gl.raw.viewport(0, side, side, side) };
        let u = self.gl.use_program(&self.arrow);
        u.f("uTime", view.scene.time()).f("uShift", 5.0).f("uPressed", 0.0).f("uUsable", 1.0).v4("uPoke", [0.0; 4]);
        palette(&u, view.look);
        for held in (0..9).map(|i| view.cubes.held(i)) {
            u.matrix("uMatrix", &held.matrix).matrix("uTurn", &held.turn).v4("uAt", held.at).f("uLevel", held.level);
            self.gl.draw(&self.cube);
        }
        // SAFETY: as above.
        unsafe { self.gl.raw.viewport(0, 0, side, side) };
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
        u.i("uKind", 0);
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
        for (rect, level, shown, y, hue) in [
            (view.layout.deeper, view.deeper.stance.level, view.arrows, 3.0, hue),
            (view.layout.nearer, view.nearer.stance.level, view.arrows, 2.0, hue),
            (view.layout.cubes, view.cubes.level(), view.cubed, 1.0, hue),
            (view.layout.lamp, lamp.stance.level.max(0.55 * sun), view.arrows, 0.0, shine),
        ] {
            if shown <= 0.0 {
                continue;
            }
            let u = self.room_of(view, &self.control);
            u.v4("uPart", [rect.x / w, 1.0 - (rect.y + rect.h) / h, rect.w / w, rect.h / h])
                .picture("uArrows", 0, Some(&canvas.picture))
                .v4("uCrop", [0.0, y / 4.0, 1.0, 0.25])
                .f("uAlpha", shown)
                .v3("uHue", hue)
                .f("uLevel", level);
            self.gl.draw(&self.grid);
        }
    }

    fn draw_lens(&self, view: &View) {
        let Some(canvas) = &self.canvas else { return };
        let paper = view.layout.paper;
        let center = (paper.x + paper.w / 2.0, paper.y + paper.h * 0.42);
        let reach = [0.0, view.layout.width]
            .iter()
            .flat_map(|x| [0.0, view.layout.height].map(|y| (x - center.0).hypot(y - center.1)))
            .fold(0.0, f32::max);
        let u = self.room_of(view, &self.lens);
        u.v4("uPart", [0.0, 0.0, 1.0, 1.0])
            .picture("uScene", 0, Some(&canvas.picture))
            .v2("uCenter", center.0, center.1)
            .f("uSplit", view.scene.split())
            .v3("uRing", view.scene.ring(reach))
            .i("uTaps", view.look.weights.len() as i32)
            .v3s("uWeights", &view.look.weights);
        palette(&u, view.look);
        self.gl.draw(&self.grid);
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
        assert_eq!(look.account(11)[0], 11.0 / 12.0);
        let none = Look::new(&gdk::RGBA::WHITE, &gdk::RGBA::WHITE, &[]);
        assert_eq!(none.colors, vec![NO_ACCOUNT]);
    }
}
