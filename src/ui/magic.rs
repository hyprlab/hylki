//! Magic Focus Mode: the window falls away, the open message becomes a
//! sheet of paper in a dark room, and the rest of the list stands behind it
//! as a stack to walk through.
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

use crate::i18n::i18n;
use crate::ui::reader_swap::ReaderSwap;

mod arrows;
mod camera;
mod draw;
mod film;
mod gl;
mod page;
mod pieces;
mod scene;

use camera::Layout;
use draw::{Look, Painter};
use page::Inks;
pub(crate) use page::Page;
pub(crate) use scene::Key;
use scene::Scene;

/// What is asked of the app.
#[derive(Clone, Debug)]
pub(crate) enum MagicEvent {
    /// Walk so many conversations deeper into the stack, or back out of it.
    Step(i32),
    /// A sheet further back was clicked.
    Open(Key),
    /// Back to the window.
    Leave,
    /// The pointer is on the handle: show the sidebar.
    Sidebar,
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
    /// The picture of the window is being taken, or its first frame drawn.
    Opening,
    On,
    /// The window is being put together again.
    Closing,
}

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
    deeper: gtk::Button,
    nearer: gtk::Button,
    caption: gtk::Label,
    painter: RefCell<Option<Painter>>,
    scene: RefCell<Scene>,
    /// The list as last told, for a scene not begun yet.
    stack: RefCell<Vec<(Key, i32)>>,
    look: RefCell<Option<(Look, Inks)>>,
    accounts: RefCell<Accounts>,
    pages: RefCell<HashMap<Key, Page>>,
    /// The sheets that wear the reader's picture.
    read: RefCell<HashSet<Key>>,
    state: Cell<State>,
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
    /// The film stands while the window is being put together under it.
    paused: Cell<bool>,
    controls: Cell<f32>,
    levels: [Cell<f32>; 4],
    lit: Cell<Option<Key>>,
    glow: Cell<f32>,
    wheel: Cell<(f64, Option<Instant>)>,
    ticking: Cell<bool>,
    last: Cell<i64>,
    measure: Box<dyn Fn(&gtk::Widget) -> Measured>,
    emit: Box<dyn Fn(MagicEvent)>,
}

/// The stage. Cheap to clone.
#[derive(Clone)]
pub(crate) struct MagicStage(Rc<Inner>);

impl MagicStage {
    /// A stage over `panes`, which `root` then holds in their place.
    /// `home` is the box the reader is in.
    pub(crate) fn new(
        panes: &impl IsA<gtk::Widget>,
        home: &gtk::Box,
        swap: &ReaderSwap,
        measure: impl Fn(&gtk::Widget) -> Measured + 'static,
        emit: impl Fn(MagicEvent) + 'static,
    ) -> Self {
        let stage = gtk::Overlay::new();
        stage.add_css_class("magic-stage");
        stage.set_visible(false);
        let face = gtk::Box::new(gtk::Orientation::Vertical, 0);
        face.add_css_class("magic-face");
        face.set_overflow(gtk::Overflow::Hidden);

        // Along the top the window can be moved, as by its header bar.
        let strip = gtk::WindowHandle::new();
        let deeper = arrow_button(&i18n("Next message"));
        let nearer = arrow_button(&i18n("Previous message"));
        let handle = gtk::Button::new();
        handle.add_css_class("magic-handle");
        handle.set_tooltip_text(Some(&i18n("Show sidebar")));
        handle.set_focus_on_click(false);
        let close = gtk::Button::from_icon_name("window-close-symbolic");
        close.add_css_class("magic-close");
        close.add_css_class("circular");
        close.set_tooltip_text(Some(&i18n("Leave Magic Focus Mode")));
        close.set_focus_on_click(false);
        let caption = gtk::Label::new(None);
        caption.add_css_class("magic-caption");
        caption.set_ellipsize(gtk::pango::EllipsizeMode::End);
        caption.set_can_target(false);

        for w in [
            strip.upcast_ref::<gtk::Widget>(),
            face.upcast_ref(),
            deeper.upcast_ref(),
            nearer.upcast_ref(),
            handle.upcast_ref(),
            close.upcast_ref(),
            caption.upcast_ref(),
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
                handle.clone().upcast(),
                close.clone().upcast(),
                caption.clone().upcast(),
            ],
            painter: RefCell::default(),
            scene: RefCell::new(Scene::new()),
            stack: RefCell::default(),
            look: RefCell::default(),
            accounts: RefCell::default(),
            pages: RefCell::default(),
            read: RefCell::default(),
            state: Cell::new(State::Off),
            still: RefCell::default(),
            buffer: Cell::new((0, 0)),
            set_for: Cell::new((0.0, 0.0)),
            resized: Cell::new(None),
            shown: Cell::new(0.0),
            changed: Cell::new(Instant::now()),
            paused: Cell::new(false),
            controls: Cell::new(0.0),
            levels: Default::default(),
            lit: Cell::new(None),
            glow: Cell::new(0.0),
            wheel: Cell::new((0.0, None)),
            ticking: Cell::new(false),
            last: Cell::new(0),
            measure: Box::new(measure),
            emit: Box::new(emit),
            stage,
            face,
            deeper,
            nearer,
            caption,
        });
        let this = Self(inner);
        this.place_children(&strip, &handle, &close);
        this.wire(&handle, &close);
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

    fn layout(&self) -> Layout {
        let stage = &self.0.stage;
        Layout::new(stage.width().max(1) as f32, stage.height().max(1) as f32)
    }

    fn emit(&self, event: MagicEvent) {
        (self.0.emit)(event);
    }

    /// Every part of the stage by the window's layout, which the drawing
    /// goes by too.
    fn place_children(&self, strip: &gtk::WindowHandle, handle: &gtk::Button, close: &gtk::Button) {
        let weak = Rc::downgrade(&self.0);
        let (strip, handle, close) = (strip.downgrade(), handle.downgrade(), close.downgrade());
        self.0.stage.connect_get_child_position(move |stage, child| {
            let inner = weak.upgrade()?;
            let (w, h) = (stage.width(), stage.height());
            let layout = Layout::new(w.max(1) as f32, h.max(1) as f32);
            let at = |r: camera::Rect| gdk::Rectangle::new(r.x as i32, r.y as i32, r.w.max(1.0) as i32, r.h.max(1.0) as i32);
            let is = |w: Option<gtk::Widget>| w.as_ref() == Some(child);
            if child == inner.face.upcast_ref::<gtk::Widget>() {
                Some(at(layout.face()))
            } else if child == inner.deeper.upcast_ref::<gtk::Widget>() {
                Some(at(layout.deeper))
            } else if child == inner.nearer.upcast_ref::<gtk::Widget>() {
                Some(at(layout.nearer))
            } else if is(strip.upgrade().and_upcast()) {
                Some(gdk::Rectangle::new(0, 0, w, 48))
            } else if is(handle.upgrade().and_upcast()) {
                Some(gdk::Rectangle::new(0, (h - 160) / 2, 30, 160))
            } else if is(close.upgrade().and_upcast()) {
                Some(gdk::Rectangle::new(w - 34 - 12, 12, 34, 34))
            } else {
                let (_, wide, _, _) = child.measure(gtk::Orientation::Horizontal, -1);
                let wide = wide.min(w - 24).max(1);
                // Under the sheet, or above the arrows where those are.
                let foot = (layout.paper.y + layout.paper.h) as i32;
                let y = if layout.deeper.y as i32 > foot { h - 26 } else { foot + 18 };
                Some(gdk::Rectangle::new((w - wide) / 2, y, wide, 24))
            }
        });
    }

    fn wire(&self, handle: &gtk::Button, close: &gtk::Button) {
        let on = |button: &gtk::Button, event: MagicEvent| {
            let weak = Rc::downgrade(&self.0);
            button.connect_clicked(move |_| {
                if let Some(inner) = weak.upgrade() {
                    (inner.emit)(event.clone());
                }
            });
        };
        on(&self.0.deeper, MagicEvent::Step(1));
        on(&self.0.nearer, MagicEvent::Step(-1));
        on(handle, MagicEvent::Sidebar);
        on(close, MagicEvent::Leave);
        let motion = gtk::EventControllerMotion::new();
        let weak = Rc::downgrade(&self.0);
        motion.connect_enter(move |_, _, _| {
            if let Some(inner) = weak.upgrade().filter(|i| i.state.get() == State::On) {
                (inner.emit)(MagicEvent::Sidebar);
            }
        });
        handle.add_controller(motion);
        // The arrows are drawn in the room; the buttons only say how they
        // are held.
        for button in [&self.0.deeper, &self.0.nearer] {
            let weak = Rc::downgrade(&self.0);
            button.connect_state_flags_changed(move |_, _| {
                if let Some(inner) = weak.upgrade() {
                    MagicStage(inner).wake();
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
            // A dialog, a menu and a text field keep their keys, and the
            // sidebar slid out over the room keeps its arrows.
            let place = place_of(gtk::prelude::GtkWindowExt::focus(&window), &inner.root);
            let ours = place == Place::Stage || (place == Place::Sidebar && key == gdk::Key::Escape);
            if !ours || crate::ui::keymap::focus_is_text(&window) {
                return glib::Propagation::Proceed;
            }
            let event = match key {
                gdk::Key::Up | gdk::Key::Right | gdk::Key::KP_Up | gdk::Key::KP_Right => MagicEvent::Step(1),
                gdk::Key::Down | gdk::Key::Left | gdk::Key::KP_Down | gdk::Key::KP_Left => MagicEvent::Step(-1),
                gdk::Key::Escape => MagicEvent::Leave,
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
    fn wire_area(&self, area: &gtk::GLArea) {
        let motion = gtk::EventControllerMotion::new();
        let weak = Rc::downgrade(&self.0);
        let hover = move |at: Option<(f64, f64)>| {
            let Some(inner) = weak.upgrade() else { return };
            let this = MagicStage(inner);
            let layout = this.layout();
            let front = this.0.scene.borrow().front();
            // Not while sheets pass under a pointer that stands still.
            let still = this.0.scene.borrow().front_settled();
            let key = at
                .filter(|_| still)
                .and_then(|(x, y)| this.0.scene.borrow().pick(&layout, x as f32, y as f32))
                .filter(|k| Some(*k) != front);
            if key != this.0.lit.get() {
                if key.is_some() {
                    this.0.glow.set(0.0);
                }
                this.0.lit.set(key);
                if let Some(area) = this.0.area.borrow().as_ref() {
                    area.set_cursor_from_name(key.map(|_| "pointer"));
                }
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
            let this = MagicStage(inner);
            let key = this.0.scene.borrow().pick(&this.layout(), x as f32, y as f32);
            let front = this.0.scene.borrow().front();
            if let Some(key) = key.filter(|k| Some(*k) != front) {
                this.emit(MagicEvent::Open(key));
            }
        });
        area.add_controller(click);

        // Beside the sheet the wheel walks the stack, a notch a message.
        let scroll = gtk::EventControllerScroll::new(gtk::EventControllerScrollFlags::VERTICAL);
        let weak = Rc::downgrade(&self.0);
        scroll.connect_scroll(move |_, _, dy| {
            let Some(inner) = weak.upgrade().filter(|i| i.state.get() == State::On) else {
                return glib::Propagation::Proceed;
            };
            let (sum, last) = inner.wheel.get();
            let sum = if sum * dy < 0.0 { dy } else { sum + dy };
            let rested = last.is_none_or(|at| at.elapsed().as_millis() > 90);
            if sum.abs() >= 1.0 && rested {
                inner.wheel.set((0.0, Some(Instant::now())));
                (inner.emit)(MagicEvent::Step(sum.signum() as i32));
            } else {
                inner.wheel.set((sum.clamp(-1.5, 1.5), last));
            }
            glib::Propagation::Stop
        });
        area.add_controller(scroll);
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Place {
    Stage,
    Sidebar,
    Elsewhere,
}

/// Where the keyboard is. The stage's holder is the content of the split
/// view the sidebar slides out of.
fn place_of(focus: Option<gtk::Widget>, root: &gtk::Overlay) -> Place {
    let Some(focus) = focus.filter(|f| !root.is_ancestor(f)) else {
        return Place::Stage;
    };
    let mut at = Some(focus);
    while let Some(w) = at {
        if w.is::<gtk::Popover>() {
            return Place::Elsewhere;
        }
        if w == *root {
            return Place::Stage;
        }
        if w.is::<adw::OverlaySplitView>() && root.is_ancestor(&w) {
            return Place::Sidebar;
        }
        at = w.parent();
    }
    Place::Elsewhere
}

fn arrow_button(name: &str) -> gtk::Button {
    let button = gtk::Button::new();
    button.add_css_class("magic-arrow");
    button.set_has_tooltip(true);
    let text = name.to_string();
    // Clear of the whole button: by the pointer it would lie on the arrow.
    button.connect_query_tooltip(move |button, _, _, _, tip| {
        tip.set_text(Some(&text));
        tip.set_tip_area(&gdk::Rectangle::new(0, 0, button.width(), button.height()));
        true
    });
    button.update_property(&[gtk::accessible::Property::Label(name)]);
    button.set_focus_on_click(false);
    button
}
