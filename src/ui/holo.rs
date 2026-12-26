//! Holo Mode: the window falls away, the open message becomes a sheet of
//! paper in the place the theme names, and the rest of the list stands
//! behind it as a stack to walk through.
//!
//! The room is drawn with OpenGL on one area over the panes. The message in
//! front is the reader itself, moved onto the front sheet for as long as
//! the mode lasts, so everything in it works; while the sheet moves, a
//! picture of it moves in its place. Nothing is drawn while nothing moves.
//!
//! What stands where is in [`scene`] and [`camera`], the drawing in
//! [`draw`], and the way in and out in [`film`].

use std::cell::{Cell, RefCell};
use std::collections::{HashMap, HashSet};
use std::rc::Rc;
use std::time::Instant;

use gtk::prelude::*;
use gtk::{gdk, glib, graphene};

use crate::config::HoloTheme;
use crate::i18n::i18n;
use crate::ui::reader_swap::ReaderSwap;

mod ahead;
mod arrows;
mod awake;
mod browse;
mod camera;
mod cubes;
mod desk;
mod draw;
mod drawer;
mod entry;
mod film;
mod frost;
mod gallery;
mod gl;
mod lamp;
mod lift;
mod listing;
mod live;
mod mails;
mod morph;
mod page;
mod panel;
mod photo;
mod pieces;
mod place;
mod reel;
mod relax;
mod scene;
mod scenery;
mod shove;
mod slabs;
mod slip;
mod sway;
mod wall;
mod waves;
mod wheel;

pub(crate) use ahead::{AheadReader, Order};
pub(crate) use mails::SHOWN;
use camera::Layout;
use draw::{Look, Painter};
use page::Inks;
pub(crate) use page::Page;
pub(crate) use panel::ActionGroup;
pub(crate) use slip::Marks;
use drawer::Drawer;
pub(crate) use gallery::theme_picture;
pub(in crate::ui) use live::traces_rays;
use gallery::Gallery;
use panel::Panel;
pub(crate) use scene::{DeskEnd, Key};
use scene::Scene;
use scenery::Scenery;

/// What is asked of the app.
#[derive(Clone, Debug)]
pub(crate) enum HoloEvent {
    /// Walk so many conversations deeper into the stack, or back out of it.
    Step(i32),
    /// A sheet further back was clicked.
    Open(Key),
    /// Back to the window.
    Leave,
    /// Escape: out of whatever is innermost.
    Back,
    /// The sheets are to be dark, or light, whatever the app is.
    Dark(bool),
    /// The drawer with the accounts and folders is asked for, from the
    /// keyboard or with the pointer on its handle.
    Sidebar { by_keys: bool },
    /// The panel of actions wants to know what they are now.
    Actions,
    /// The wall of all messages wants to know what is on the list, and is to
    /// be told as that changes, or needs it no more.
    Browse(bool),
    /// It wants these of the list, counted in conversations.
    Tiles(std::ops::Range<usize>),
    /// The messages are to hang in a list, or to stand in a stack.
    List(bool),
    /// Other tiles are in view, and may be without their mail.
    Mails,
    /// A theme was picked.
    Theme(HoloTheme),
    /// What is being written can be written on.
    DeskReady,
    /// The room is up and the reader on its sheet.
    TakenOver,
    /// The message in front has come to rest and can be used.
    Settled,
    /// The window is whole again.
    Gone,
    /// There is no OpenGL to draw with.
    Failed(String),
}

/// Where the window's parts are: the open message, the rows, and the panes
/// the rest is cut along.
pub(crate) struct Measured {
    pub(crate) reader: Option<graphene::Rect>,
    pub(crate) rows: Vec<(Key, graphene::Rect)>,
    pub(crate) panes: Vec<graphene::Rect>,
}

/// The accounts and their colors, in the sidebar's order.
pub(crate) type Accounts = Vec<(u32, gdk::RGBA)>;

#[derive(Clone, Copy, Debug, PartialEq)]
enum State {
    Off,
    /// The place is being built and put on the card, and then the picture of
    /// the window taken, which stands as it was until then.
    Loading,
    /// The first frame is being drawn.
    Opening,
    On,
    /// The window is being put together again.
    Closing,
}

/// What a page was drawn from, as a mark, and the size it was drawn at.
type Worn = (u64, (f32, f32));

/// The height the drawer at the left stops at in a high window.
const SIDE_HIGH: i32 = 780;

struct Inner {
    /// Holds the panes, with the stage laid over them.
    root: gtk::Overlay,
    panes: gtk::Widget,
    stage: gtk::Overlay,
    area: RefCell<Option<gtk::GLArea>>,
    /// The front sheet's face: the reader, while the mode is on.
    face: gtk::Box,
    /// Where the reader lives otherwise.
    home: gtk::Box,
    swap: ReaderSwap,
    chrome: Vec<gtk::Widget>,
    strip: gtk::WindowHandle,
    deeper: gtk::Button,
    nearer: gtk::Button,
    /// The cubes under them, and the wall of all messages those bring up.
    cubes: gtk::Button,
    cubes_drawn: RefCell<cubes::Cubes>,
    wall: RefCell<wall::Wall>,
    browse: browse::Browse,
    /// The slabs beside those: for the list of messages, and for the stack.
    slabs: slabs::Slabs,
    sheaf: slabs::Slabs,
    listing: listing::Listing,
    /// The switch between light and dark sheets.
    lamp: lamp::Lamp,
    /// What leaves only the scene.
    waves: waves::Waves,
    caption: gtk::Label,
    /// What can be done with the message in front, and its handle.
    panel: Panel,
    actions: gtk::Button,
    /// The accounts and folders, and their handle: the drawer, and the glass
    /// the sidebar is lent to while the mode is on.
    side: Drawer,
    glass: gtk::Box,
    handle: gtk::Button,
    /// The themes, and their handle.
    gallery: Gallery,
    scenes: gtk::Button,
    /// The face of the sheet being written on: a composer, while there is
    /// one. How far that has come up over its sheet, and since when it is
    /// there.
    desk: gtk::Box,
    desk_shown: Cell<f32>,
    desk_since: Cell<Instant>,
    painter: RefCell<Option<Painter>>,
    scene: RefCell<Scene>,
    /// The list as last told, for a scene not begun yet.
    stack: RefCell<Vec<(Key, i32)>>,
    look: RefCell<Option<(Look, Inks)>>,
    accounts: RefCell<Accounts>,
    pages: RefCell<HashMap<Key, Page>>,
    /// The sheets that wear a page drawn ahead of opening them.
    real: RefCell<HashMap<Key, Worn>>,
    /// Where the reader is that draws those, unseen on the front sheet.
    ahead: gtk::Box,
    /// The mails on the tiles of the wall, and the readers that draw those.
    mails: mails::Mails,
    /// The sheets to be set again for another width, once they lie still,
    /// and since when the reader has had that width.
    stale: RefCell<HashSet<Key>>,
    /// The sheets whose page is in colors no longer used.
    worn_out: RefCell<HashSet<Key>>,
    /// Since when the sheets go from light to dark or back, whether the
    /// front one still has to, and when the last of the others did.
    recolored: Cell<Option<Instant>>,
    front_first: Cell<bool>,
    turned_at: Cell<Option<Instant>>,
    reface: Cell<Option<Instant>>,
    state: Cell<State>,
    /// When the mode was asked for, when its area was laid over the window,
    /// and whether that has all it needs.
    entered: Cell<Instant>,
    raised: Cell<Instant>,
    loaded: Cell<bool>,
    /// The window's picture on its way to the card, and its size.
    still: RefCell<Option<(gdk::Texture, (f32, f32))>>,
    /// The buffer, in its own pixels.
    buffer: Cell<(i32, i32)>,
    /// The size the pages were set for, and when it last changed.
    set_for: Cell<(f32, f32)>,
    resized: Cell<Option<Instant>>,
    /// How far the reader has come up over its sheet, and since when it
    /// may: what is in front changed then.
    shown: Cell<f32>,
    changed: Cell<Instant>,
    /// The reader has no message: it says so, which is not for a sheet.
    empty: Cell<bool>,
    /// The film stands while the window is being put together under it.
    paused: Cell<bool>,
    /// The way in or out that comes next is to be slow.
    slowly: Cell<bool>,
    /// When it is left alone for long enough that only the place stays.
    relax: relax::Relax,
    awake: awake::Awake,
    controls: Cell<f32>,
    /// How far the drawers at the right, at the left and at the top are out,
    /// 0 to 1.
    drawer: Cell<f32>,
    side_out: Cell<f32>,
    gallery_out: Cell<f32>,
    /// How the arrows are held: the deeper one, then the nearer.
    sways: RefCell<[sway::Sway; 2]>,
    /// How the drawer at the right pushes the controls about.
    shove: RefCell<shove::Shove>,
    /// The sheet the pointer is on.
    over: Cell<Option<Key>>,
    wheel: wheel::Wheel,
    /// What is behind the sheets, and when it was last drawn.
    scenery: Scenery,
    drawn: Cell<i64>,
    ticking: Cell<bool>,
    last: Cell<i64>,
    measure: Box<dyn Fn(&gtk::Widget) -> Measured>,
    emit: Rc<dyn Fn(HoloEvent)>,
}

/// The stage. Cheap to clone.
#[derive(Clone)]
pub(crate) struct HoloStage(Rc<Inner>);

impl Inner {
    /// The window as it is laid out with all at rest and no drawer out.
    fn laid(&self, w: i32, h: i32) -> Layout {
        let (w, h) = (w.max(1) as f32, h.max(1) as f32);
        let layout = if self.scene.borrow().writing { Layout::writing(w, h) } else { Layout::new(w, h) };
        let one = |up: bool| f32::from(u8::from(up));
        layout.before_list(one(self.listing.reel.borrow().is_up())).before_wall(one(self.wall.borrow().is_up()))
    }

    fn layout_to(&self, w: i32, h: i32) -> Layout {
        let layout = self.laid(w, h);
        let edge = self.pushes(&layout).filter(|_| self.panel.open());
        edge.map_or(layout, |edge| layout.with_controls(layout.squeezed(edge)))
    }

    /// The buttons of the controls, in the order of `Layout::controls`.
    fn controls_there(&self) -> [&gtk::Button; 7] {
        [&self.deeper, &self.nearer, &self.slabs.button, &self.sheaf.button, &self.cubes, &self.lamp.button, &self.waves.button]
    }

    fn drawers(&self) -> [&Drawer; 3] {
        [self.panel.drawer(), &self.side, self.gallery.drawer()]
    }

    fn drawer_open(&self) -> bool {
        self.drawers().into_iter().any(Drawer::is_open)
    }

    /// Send every drawer away but `kept`.
    fn close_but(&self, kept: Option<&Drawer>) {
        for drawer in self.drawers() {
            if kept.is_none_or(|k| k.widget() != drawer.widget()) {
                drawer.close();
            }
        }
    }
}

impl HoloStage {
    /// A stage over `panes`, which `root` then holds in their place.
    /// `home` is the box the reader is in.
    pub(crate) fn new(
        panes: &impl IsA<gtk::Widget>,
        home: &gtk::Box,
        swap: &ReaderSwap,
        measure: impl Fn(&gtk::Widget) -> Measured + 'static,
        emit: impl Fn(HoloEvent) + 'static,
    ) -> Self {
        let stage = gtk::Overlay::new();
        stage.add_css_class("holo-stage");
        stage.set_visible(false);
        let face = gtk::Box::new(gtk::Orientation::Vertical, 0);
        face.add_css_class("holo-face");
        face.set_overflow(gtk::Overflow::Hidden);

        let ahead = gtk::Box::new(gtk::Orientation::Vertical, 0);
        ahead.set_opacity(film::UNSEEN);
        ahead.set_can_target(false);
        ahead.set_can_focus(false);
        ahead.set_overflow(gtk::Overflow::Hidden);
        ahead.update_state(&[gtk::accessible::State::Hidden(true)]);
        let mails = mails::Mails::new();

        // Along the top the window can be moved, as by its header bar.
        let strip = gtk::WindowHandle::new();
        let deeper = arrow_button(&i18n("Next message"));
        let nearer = arrow_button(&i18n("Previous message"));
        let cubes = arrow_button(&i18n("Show all messages"));
        let browse = browse::Browse::new();
        let slabs = slabs::Slabs::new(arrow_button(&i18n("Show message list")), &slabs::LIST);
        let sheaf = slabs::Slabs::new(arrow_button(&i18n("Show message stack")), &slabs::STACK);
        let listing = listing::Listing::new();
        let lamp = lamp::Lamp::new(arrow_button(""));
        let waves = waves::Waves::new(arrow_button(&i18n("Show only the scene")));
        let handle = gtk::Button::new();
        handle.add_css_class("holo-handle");
        handle.set_tooltip_text(Some(&i18n("Show sidebar")));
        handle.set_focus_on_click(false);
        let actions = gtk::Button::new();
        actions.add_css_class("holo-handle");
        actions.add_css_class("end");
        actions.set_tooltip_text(Some(&i18n("Show message actions")));
        actions.set_focus_on_click(false);
        let desk = gtk::Box::new(gtk::Orientation::Vertical, 0);
        desk.add_css_class("holo-desk");
        desk.set_overflow(gtk::Overflow::Hidden);
        desk.set_visible(false);
        let emit: Rc<dyn Fn(HoloEvent)> = Rc::new(emit);
        let ask = emit.clone();
        let panel = Panel::new(move || ask(HoloEvent::Actions));
        let glass = gtk::Box::new(gtk::Orientation::Vertical, 0);
        glass.add_css_class("holo-side");
        glass.set_overflow(gtk::Overflow::Hidden);
        let side = Drawer::new(&glass, gtk::PositionType::Left);
        let scenes = gtk::Button::new();
        scenes.add_css_class("holo-handle");
        // Not "top": GTK's overlay hands that class out itself.
        scenes.add_css_class("upper");
        scenes.set_tooltip_text(Some(&i18n("Show themes")));
        scenes.set_focus_on_click(false);
        let picked = Rc::<std::cell::OnceCell<std::rc::Weak<Inner>>>::default();
        let stage_of = picked.clone();
        let gallery = Gallery::new(move |theme, card| {
            if let Some(inner) = stage_of.get().and_then(std::rc::Weak::upgrade) {
                HoloStage(inner).pick_theme(theme, card);
            }
        });
        let content = adw::ButtonContent::new();
        content.set_icon_name("adw-application-exit-symbolic");
        content.set_label(&i18n("Exit"));
        let close = gtk::Button::new();
        close.set_child(Some(&content));
        close.add_css_class("holo-close");
        close.set_tooltip_text(Some(&i18n("Exit Holo Mode")));
        close.set_focus_on_click(false);
        let caption = gtk::Label::new(None);
        caption.add_css_class("holo-caption");
        caption.set_ellipsize(gtk::pango::EllipsizeMode::End);
        caption.set_can_target(false);

        for w in [
            ahead.upcast_ref::<gtk::Widget>(),
            mails.seat().upcast_ref(),
            strip.upcast_ref(),
            face.upcast_ref(),
            deeper.upcast_ref(),
            nearer.upcast_ref(),
            browse.bar.upcast_ref(),
            browse.hint.upcast_ref(),
            listing.bar.upcast_ref(),
            slabs.button.upcast_ref(),
            sheaf.button.upcast_ref(),
            cubes.upcast_ref(),
            lamp.button.upcast_ref(),
            waves.button.upcast_ref(),
            handle.upcast_ref(),
            actions.upcast_ref(),
            close.upcast_ref(),
            caption.upcast_ref(),
            desk.upcast_ref(),
            panel.drawer().widget().upcast_ref(),
            side.widget().upcast_ref(),
            scenes.upcast_ref(),
            gallery.drawer().widget().upcast_ref(),
        ] {
            stage.add_overlay(w);
        }
        let root = gtk::Overlay::new();
        root.set_child(Some(panes));
        root.add_overlay(&stage);

        let inner = Rc::new(Inner {
            root,
            panes: panes.clone().upcast(),
            area: RefCell::default(),
            home: home.clone(),
            swap: swap.clone(),
            chrome: vec![
                strip.clone().upcast(),
                close.clone().upcast(),
            ],
            strip: strip.clone(),
            painter: RefCell::default(),
            scene: RefCell::new(Scene::new()),
            stack: RefCell::default(),
            look: RefCell::default(),
            accounts: RefCell::default(),
            pages: RefCell::default(),
            real: RefCell::default(),
            ahead,
            mails,
            stale: RefCell::default(),
            worn_out: RefCell::default(),
            recolored: Cell::new(None),
            front_first: Cell::new(false),
            turned_at: Cell::new(None),
            reface: Cell::new(None),
            state: Cell::new(State::Off),
            entered: Cell::new(Instant::now()),
            raised: Cell::new(Instant::now()),
            loaded: Cell::default(),
            still: RefCell::default(),
            buffer: Cell::new((0, 0)),
            set_for: Cell::new((0.0, 0.0)),
            resized: Cell::new(None),
            shown: Cell::new(0.0),
            changed: Cell::new(Instant::now()),
            empty: Cell::new(false),
            paused: Cell::new(false),
            slowly: Cell::new(false),
            relax: Default::default(),
            awake: Default::default(),
            controls: Cell::new(0.0),
            drawer: Cell::new(0.0),
            side_out: Cell::new(0.0),
            gallery_out: Cell::new(0.0),
            sways: Default::default(),
            shove: Default::default(),
            over: Cell::new(None),
            wheel: Default::default(),
            scenery: Scenery::default(),
            drawn: Cell::new(0),
            ticking: Cell::new(false),
            last: Cell::new(0),
            measure: Box::new(measure),
            emit,
            stage,
            face,
            deeper,
            nearer,
            cubes,
            cubes_drawn: RefCell::default(),
            slabs,
            sheaf,
            listing,
            lamp,
            waves,
            wall: RefCell::default(),
            browse,
            caption,
            panel,
            actions,
            side,
            glass,
            handle,
            gallery,
            scenes,
            desk,
            desk_shown: Cell::new(0.0),
            desk_since: Cell::new(Instant::now()),
        });
        let _ = picked.set(Rc::downgrade(&inner));
        let this = Self(inner);
        this.place_children(&strip, &close);
        this.wire(&close);
        // It lies over the stack's farthest sheets.
        this.wire_area(&strip);
        let weak = Rc::downgrade(&this.0);
        swap.connect_revealed(move |ready| {
            if let Some(inner) = weak.upgrade().filter(|i| ready && i.state.get() == State::On) {
                HoloStage(inner).reader_ready();
            }
        });
        this
    }

    /// The panes with the stage over them.
    pub(crate) fn root(&self) -> &gtk::Overlay {
        &self.0.root
    }

    /// Whether the stage is up, on its way in or out included.
    pub(crate) fn up(&self) -> bool {
        self.0.state.get() != State::Off
    }

    /// Whether `key`'s page is set already.
    pub(crate) fn knows(&self, key: Key) -> bool {
        self.0.pages.borrow().contains_key(&key)
    }

    /// The window as it is laid out at this moment.
    fn layout(&self) -> Layout {
        let stage = &self.0.stage;
        let layout = self.0.scene.borrow().layout(stage.width().max(1) as f32, stage.height().max(1) as f32);
        let layout = layout.before_list(self.0.listing.reel.borrow().shown()).before_wall(self.0.wall.borrow().shown());
        layout.with_controls(self.0.shove.borrow().places(layout.controls()))
    }

    /// And as it will be once all is at rest, which the widgets over it are
    /// laid out for.
    fn layout_to(&self) -> Layout {
        let stage = &self.0.stage;
        self.0.layout_to(stage.width(), stage.height())
    }

    /// What can be done with the message in front, if the panel is out.
    pub(crate) fn set_actions(&self, groups: Vec<ActionGroup>) {
        self.0.panel.set(groups);
    }

    pub(crate) fn actions_shown(&self) -> bool {
        self.0.panel.open()
    }

    /// Where a menu of the message's opens: at the action that asked for it,
    /// or at the panel's handle.
    pub(crate) fn anchor(&self) -> gtk::Button {
        self.0.panel.anchor().unwrap_or_else(|| self.0.actions.clone())
    }

    /// Whether the drawer at the left has the sidebar in it.
    pub(crate) fn has_side(&self) -> bool {
        self.0.glass.first_child().is_some()
    }

    /// Put `sidebar` on the glass of the drawer at the left, `width` wide.
    pub(crate) fn set_side(&self, sidebar: &impl IsA<gtk::Widget>, width: i32) {
        self.0.glass.append(sidebar);
        self.size_side(width);
    }

    pub(crate) fn size_side(&self, width: i32) {
        self.0.glass.set_size_request(width, -1);
    }

    /// Give the sidebar back.
    pub(crate) fn take_side(&self) -> Option<gtk::Widget> {
        let sidebar = self.0.glass.first_child()?;
        self.0.glass.remove(&sidebar);
        Some(sidebar)
    }

    /// Slide the drawer at the left out. `by_keys` puts the keyboard on what
    /// is open in it.
    pub(crate) fn show_side(&self, by_keys: bool) {
        let inner = &self.0;
        if inner.state.get() != State::On {
            return;
        }
        inner.close_but(Some(&inner.side));
        if !by_keys {
            inner.side.open();
            return;
        }
        let glass = inner.glass.downgrade();
        inner.side.open_for_keys(move || {
            let Some(glass) = glass.upgrade() else { return };
            if !picked_row(glass.upcast_ref()).is_some_and(|row| row.grab_focus()) {
                glass.child_focus(gtk::DirectionType::TabForward);
            }
        });
    }

    pub(crate) fn side_shown(&self) -> bool {
        self.0.side.is_open()
    }

    /// Whether the keyboard is in a drawer, which it then stays in.
    pub(crate) fn drawer_has_keys(&self) -> bool {
        let focus = self.0.root.root().and_then(|r| r.focus());
        self.0.drawers().into_iter().any(|d| d.has(focus.as_ref()))
    }

    /// Send the drawers away, and the keyboard back to the message if it
    /// was in one.
    pub(crate) fn close_drawers(&self) {
        let had = self.drawer_has_keys();
        self.0.close_but(None);
        if had {
            self.free_keys();
            self.emit(HoloEvent::Settled);
        }
    }

    /// Take the keyboard out of a drawer the pointer picked something in, so
    /// that the arrows are the stack's again.
    pub(crate) fn free_keys(&self) {
        if let Some(root) = self.0.root.root().filter(|_| self.drawer_has_keys()) {
            root.set_focus(None::<&gtk::Widget>);
        }
    }

    /// Seat `reader`, which draws pages ahead of their being opened, where
    /// the front sheet's message is: only what is on screen is laid out and
    /// drawn, at the size it has there.
    pub(crate) fn seat_ahead(&self, reader: &impl IsA<gtk::Widget>) {
        self.clear_ahead();
        self.0.ahead.append(reader);
    }

    /// Take none of the pages drawn ahead for current, and their reader away.
    pub(crate) fn forget_ahead(&self) {
        self.clear_ahead();
        self.0.real.borrow_mut().clear();
    }

    fn clear_ahead(&self) {
        while let Some(left) = self.0.ahead.first_child() {
            self.0.ahead.remove(&left);
        }
    }

    fn emit(&self, event: HoloEvent) {
        (self.0.emit)(event);
    }

    /// Every part of the stage by the window's layout, which the drawing
    /// goes by too.
    fn place_children(&self, strip: &gtk::WindowHandle, close: &gtk::Button) {
        let weak = Rc::downgrade(&self.0);
        let (strip, close) = (strip.downgrade(), close.downgrade());
        self.0.stage.connect_get_child_position(move |stage, child| {
            let inner = weak.upgrade()?;
            let (w, h) = (stage.width(), stage.height());
            let layout = inner.layout_to(w, h);
            let at = |r: camera::Rect| gdk::Rectangle::new(r.x as i32, r.y as i32, r.w.max(1.0) as i32, r.h.max(1.0) as i32);
            let is = |w: Option<gtk::Widget>| w.as_ref() == Some(child);
            if child == inner.face.upcast_ref::<gtk::Widget>() || child == inner.ahead.upcast_ref::<gtk::Widget>() {
                Some(at(layout.face()))
            } else if child == inner.mails.seat().upcast_ref::<gtk::Widget>() {
                Some(inner.mails.place())
            } else if child == inner.desk.upcast_ref::<gtk::Widget>() {
                Some(at(layout.desk))
            } else if child == inner.actions.upcast_ref::<gtk::Widget>() {
                Some(morph::handle_place(gtk::PositionType::Right, w, h))
            } else if child == inner.panel.drawer().widget().upcast_ref::<gtk::Widget>() {
                // As large as it needs to be, at the middle of the edge.
                None
            } else if child == inner.side.widget().upcast_ref::<gtk::Widget>() {
                // As high whatever it lists, so that it stands still while
                // one account after another is looked at.
                let (_, wide, _, _) = child.measure(gtk::Orientation::Horizontal, -1);
                let high = (h - 2 * drawer::EDGE).clamp(1, SIDE_HIGH);
                Some(gdk::Rectangle::new(0, (h - high) / 2, wide, high))
            } else if child == inner.deeper.upcast_ref::<gtk::Widget>() {
                Some(at(layout.deeper))
            } else if child == inner.nearer.upcast_ref::<gtk::Widget>() {
                Some(at(layout.nearer))
            } else if child == inner.cubes.upcast_ref::<gtk::Widget>() {
                Some(at(layout.cubes))
            } else if child == inner.slabs.button.upcast_ref::<gtk::Widget>() {
                Some(at(layout.slabs))
            } else if child == inner.sheaf.button.upcast_ref::<gtk::Widget>() {
                Some(at(layout.sheaf))
            } else if child == inner.listing.bar.upcast_ref::<gtk::Widget>() {
                Some(inner.listing.bar_place(&layout))
            } else if child == inner.lamp.button.upcast_ref::<gtk::Widget>() {
                Some(at(layout.lamp))
            } else if child == inner.waves.button.upcast_ref::<gtk::Widget>() {
                Some(at(layout.waves))
            } else if child == inner.browse.bar.upcast_ref::<gtk::Widget>() {
                let (_, wide, _, _) = child.measure(gtk::Orientation::Horizontal, -1);
                Some(gdk::Rectangle::new(w - wide, 12, wide, (h - 24).max(1)))
            } else if child == inner.browse.hint.upcast_ref::<gtk::Widget>() {
                Some(browse::hint_place(&layout.controls()[inner.browse.hinted.get().min(6)], child, w, h))
            } else if is(strip.upgrade().and_upcast()) {
                Some(gdk::Rectangle::new(0, 0, w, 48))
            } else if child == inner.handle.upcast_ref::<gtk::Widget>() {
                Some(morph::handle_place(gtk::PositionType::Left, w, h))
            } else if child == inner.scenes.upcast_ref::<gtk::Widget>() {
                Some(morph::handle_place(gtk::PositionType::Top, w, h))
            } else if child == inner.gallery.drawer().widget().upcast_ref::<gtk::Widget>() {
                Some(inner.gallery.place(w, h))
            } else if is(close.upgrade().and_upcast()) {
                let (_, wide, _, _) = child.measure(gtk::Orientation::Horizontal, -1);
                // At the foot, on the left: right at the edge where the arrows
                // are above it.
                let off = if layout.deeper.y > layout.paper.y + layout.paper.h { 4 } else { 12 };
                Some(gdk::Rectangle::new(12, h - 36 - off, wide, 36))
            } else {
                let (_, wide, _, _) = child.measure(gtk::Orientation::Horizontal, -1);
                let wide = wide.min(w - 24).max(1);
                // Under the sheet, or under the arrows where those are.
                let foot = (layout.paper.y + layout.paper.h) as i32;
                if (layout.deeper.y as i32) <= foot {
                    return Some(gdk::Rectangle::new((w - wide) / 2, foot + 18, wide, 24));
                }
                // There the Exit button is beside it.
                let exit = close.upgrade().map_or(0, |c| c.measure(gtk::Orientation::Horizontal, -1).1);
                let x = ((w - wide) / 2).max(20 + exit).min((w - wide).max(0));
                Some(gdk::Rectangle::new(x, h - 34, wide, 24))
            }
        });
    }

    fn wire(&self, close: &gtk::Button) {
        for (i, button) in [&self.0.deeper, &self.0.nearer].into_iter().enumerate() {
            let weak = Rc::downgrade(&self.0);
            button.connect_clicked(move |_| {
                if let Some(this) = weak.upgrade().map(HoloStage) {
                    this.emit(HoloEvent::Step(this.ways()[i]));
                }
            });
        }
        let (weak, shift) = (Rc::downgrade(&self.0), crate::ui::shift_presses(close));
        close.connect_clicked(move |_| {
            if let Some(inner) = weak.upgrade() {
                inner.slowly.set(shift.take());
                (inner.emit)(HoloEvent::Leave);
            }
        });
        let motion = gtk::EventControllerMotion::new();
        let weak = Rc::downgrade(&self.0);
        motion.connect_enter(move |_, _, _| {
            if let Some(inner) = weak.upgrade().filter(|i| i.state.get() == State::On) {
                (inner.emit)(HoloEvent::Sidebar { by_keys: false });
            }
        });
        self.0.handle.add_controller(motion);
        let weak = Rc::downgrade(&self.0);
        self.0.handle.connect_clicked(move |button| {
            if let Some(inner) = weak.upgrade().filter(|i| i.state.get() == State::On) {
                (inner.emit)(HoloEvent::Sidebar { by_keys: button.has_focus() });
            }
        });
        // The other two are the stage's own affair.
        let slide = |handle: &gtk::Button, out: fn(&Inner, bool)| {
            let motion = gtk::EventControllerMotion::new();
            let weak = Rc::downgrade(&self.0);
            motion.connect_enter(move |_, _, _| {
                if let Some(inner) = weak.upgrade().filter(|i| i.state.get() == State::On) {
                    out(&inner, false);
                }
            });
            handle.add_controller(motion);
            let weak = Rc::downgrade(&self.0);
            handle.connect_clicked(move |button| {
                if let Some(inner) = weak.upgrade().filter(|i| i.state.get() == State::On) {
                    out(&inner, button.has_focus());
                }
            });
        };
        slide(&self.0.actions, |inner, by_keys| {
            inner.close_but(Some(inner.panel.drawer()));
            inner.panel.show(by_keys);
        });
        slide(&self.0.scenes, |inner, by_keys| {
            inner.close_but(Some(inner.gallery.drawer()));
            inner.gallery.show(by_keys);
        });
        for (drawer, handle) in self.0.drawers().into_iter().zip([&self.0.actions, &self.0.handle, &self.0.scenes]) {
            drawer.hang_on(handle);
            let weak = Rc::downgrade(&self.0);
            drawer.widget().connect_turned(move || {
                if let Some(inner) = weak.upgrade() {
                    // The buttons go where it pushes the controls.
                    inner.stage.queue_allocate();
                    HoloStage(inner).wake();
                }
            });
        }
        // On one of the two sheets with a widget on them the pointer is on
        // none of the stack's.
        for sheet in [&self.0.face, &self.0.desk] {
            let motion = gtk::EventControllerMotion::new();
            let weak = Rc::downgrade(&self.0);
            motion.connect_enter(move |_, _, _| {
                if let Some(inner) = weak.upgrade() {
                    inner.over.set(None);
                    let this = HoloStage(inner);
                    this.hover_list(None);
                    this.wake();
                }
            });
            sheet.add_controller(motion);
        }
        // The arrows are drawn in the room; the buttons only say how they
        // are held.
        self.wire_arrows();
        self.wire_cubes();
        self.wire_slabs();
        self.wire_sheaf();
        self.wire_lamp();
        self.wire_waves();
        for button in self.0.controls_there() {
            let weak = Rc::downgrade(&self.0);
            button.connect_state_flags_changed(move |_, _| {
                if let Some(inner) = weak.upgrade() {
                    HoloStage(inner).wake();
                }
            });
        }
    }

    /// The keys of the mode, ahead of the window's own. Up and Right go
    /// deeper into the stack, as they went back in time in Time Machine.
    pub(crate) fn key_controller(&self) -> gtk::EventControllerKey {
        let keys = gtk::EventControllerKey::new();
        keys.set_propagation_phase(gtk::PropagationPhase::Capture);
        let weak = Rc::downgrade(&self.0);
        keys.connect_key_pressed(move |keys, key, _, mods| {
            let Some(inner) = weak.upgrade().filter(|i| i.state.get() != State::Off) else {
                return glib::Propagation::Proceed;
            };
            let held = gdk::ModifierType::CONTROL_MASK
                | gdk::ModifierType::ALT_MASK
                | gdk::ModifierType::SUPER_MASK
                | gdk::ModifierType::SHIFT_MASK;
            let window = keys.widget().and_downcast::<gtk::Window>();
            let Some(window) = window.filter(|_| !mods.intersects(held)) else {
                return glib::Propagation::Proceed;
            };
            // A dialog, a menu and a text field keep their keys, and a
            // drawer the keyboard is in keeps its arrows.
            let focus = gtk::prelude::GtkWindowExt::focus(&window);
            if focus.as_ref().is_some_and(|f| f.is_ancestor(&inner.desk)) {
                return glib::Propagation::Proceed;
            }
            let on_stage = on_stage(focus.as_ref(), &inner.root);
            // Not from a menu of the drawer's, which goes first.
            if on_stage && key == gdk::Key::Escape && inner.drawer_open() {
                HoloStage(inner).close_drawers();
                return glib::Propagation::Stop;
            }
            let in_drawer = inner.drawers().into_iter().any(|d| d.has(focus.as_ref()));
            if !on_stage || in_drawer || crate::ui::keymap::focus_is_text(&window) {
                return glib::Propagation::Proceed;
            }
            if inner.wall.borrow().is_up() {
                return HoloStage(inner).wall_key(key);
            }
            if HoloStage(inner.clone()).list_up() {
                return HoloStage(inner).list_key(key);
            }
            // With a reply beside it the message keeps the arrows.
            let writing = inner.desk.first_child().is_some();
            let event = match key {
                gdk::Key::Escape => HoloEvent::Back,
                _ if writing => return glib::Propagation::Proceed,
                gdk::Key::Up | gdk::Key::Right | gdk::Key::KP_Up | gdk::Key::KP_Right => HoloEvent::Step(1),
                gdk::Key::Down | gdk::Key::Left | gdk::Key::KP_Down | gdk::Key::KP_Left => HoloEvent::Step(-1),
                _ => return glib::Propagation::Proceed,
            };
            (inner.emit)(event);
            glib::Propagation::Stop
        });
        keys
    }

    /// What the caption under the stack says.
    pub(crate) fn set_caption(&self, text: &str) {
        if self.0.caption.label() != text {
            self.0.caption.set_label(text);
            // It is placed by its own width.
            self.0.stage.queue_allocate();
        }
    }

    /// The pages of sheets not known yet, for when they are drawn.
    pub(crate) fn add_pages(&self, pages: Vec<(Key, Page)>) {
        self.0.pages.borrow_mut().extend(pages);
    }

    /// A gesture on the stage beside the sheet and its controls.
    fn wire_area(&self, area: &impl IsA<gtk::Widget>) {
        let motion = gtk::EventControllerMotion::new();
        let weak = Rc::downgrade(&self.0);
        let hover = move |at: Option<(f64, f64)>| {
            let Some(inner) = weak.upgrade() else { return };
            let this = HoloStage(inner);
            if this.hover_wall(at) || this.hover_list(at) {
                return;
            }
            let layout = this.layout();
            let front = this.0.scene.borrow().front();
            // Not while sheets pass under a pointer that stands still.
            let still = this.0.scene.borrow().front_settled();
            let key = at
                .filter(|_| still)
                .and_then(|(x, y)| this.0.scene.borrow().pick(&layout, x as f32, y as f32));
            if key != this.0.over.get() {
                this.0.over.set(key);
                let key = key.filter(|k| Some(*k) != front && !this.writing());
                this.point(key.is_some());
                this.wake();
            }
        };
        let moved = hover.clone();
        motion.connect_motion(move |_, x, y| moved(Some((x, y))));
        motion.connect_leave(move |_| hover(None));
        area.add_controller(motion);

        let click = gtk::GestureClick::new();
        let weak = Rc::downgrade(&self.0);
        click.connect_released(move |_, _, x, y| {
            let Some(inner) = weak.upgrade() else { return };
            let this = HoloStage(inner);
            if this.0.drawer_open() {
                this.close_drawers();
                return;
            }
            if this.writing() || this.click_wall(x, y) || this.click_list(x, y) {
                return;
            }
            let key = this.0.scene.borrow().pick(&this.layout(), x as f32, y as f32);
            let front = this.0.scene.borrow().front();
            if let Some(key) = key.filter(|k| Some(*k) != front) {
                this.emit(HoloEvent::Open(key));
            }
        });
        area.add_controller(click);
        self.wire_wheel(area);
        self.wire_drag(area);
    }
}

/// Whether the keyboard is on the stage `root` holds, or nowhere. A dialog
/// and a menu that is open have it to themselves.
fn on_stage(focus: Option<&gtk::Widget>, root: &gtk::Overlay) -> bool {
    let mut at = focus.filter(|f| !root.is_ancestor(*f)).cloned();
    if at.is_none() {
        return true;
    }
    while let Some(w) = at {
        if w.is::<gtk::Popover>() {
            return false;
        }
        if w == *root {
            return true;
        }
        at = w.parent();
    }
    false
}

/// The folder picked in the sidebar under `widget`, if its row is on screen.
fn picked_row(widget: &gtk::Widget) -> Option<gtk::ListBoxRow> {
    let mut child = widget.first_child();
    while let Some(c) = child {
        let row = c.downcast_ref::<gtk::ListBoxRow>().filter(|r| r.is_selected() && r.is_mapped()).cloned();
        if let Some(row) = row.or_else(|| picked_row(&c)) {
            return Some(row);
        }
        child = c.next_sibling();
    }
    None
}

fn arrow_button(name: &str) -> gtk::Button {
    let button = gtk::Button::new();
    button.add_css_class("holo-arrow");
    button.update_property(&[gtk::accessible::Property::Label(name)]);
    button.set_focus_on_click(false);
    button
}
