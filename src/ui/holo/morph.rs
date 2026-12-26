//! The handle at an edge of the window and the drawer it opens are one
//! plate of glass: it grows out of the handle into the drawer and shrinks
//! back into it. What is in the drawer keeps its size all the while and
//! comes to light as the plate uncovers it.

use std::cell::{Cell, OnceCell, RefCell};

use adw::prelude::*;
use gtk::subclass::prelude::*;
use gtk::{gdk, glib, graphene, gsk};

use super::camera::{smooth, Rect};
use super::frost;

/// How long a handle is, and how far it stands out at a side and at the top.
const LONG: f32 = 160.0;
const DEEP: f32 = 30.0;
const DEEP_TOP: f32 = 26.0;
/// How round the free corners are, of the handle and of the drawer.
const ROUND: (f32, f32) = (15.0, 26.0);
/// What the glass is tinted with, and the line around it.
const TINT: gdk::RGBA = gdk::RGBA::new(0.071, 0.082, 0.125, 0.70);
const LINE: gdk::RGBA = gdk::RGBA::new(1.0, 1.0, 1.0, 0.12);
/// How much of the plate lies past the window's edge, so that its line is
/// only on the free sides.
const PAST: f32 = 24.0;
/// The line on the handle: its size, and its way from the edge.
const GRIP: (f32, f32) = (56.0, 4.0);
const GRIP_AT: f32 = 9.0;
/// The springs out and back: how soon they calm down, and how stiff. Only
/// on the way out does it swing past.
const OUT: (f64, f64) = (0.76, 250.0);
const BACK: (f64, f64) = (1.0, 330.0);

/// Where the handle at the edge `at` is in a window that large.
pub(super) fn handle_place(at: gtk::PositionType, w: i32, h: i32) -> gdk::Rectangle {
    let r = plate(at, w as f32, h as f32, 0.0);
    gdk::Rectangle::new(r.x as i32, r.y as i32, r.w as i32, r.h as i32)
}

/// The plate in the room of a drawer `w` by `h`, `out` of the way from the
/// handle to the drawer. Both have their middle at the same place.
fn plate(at: gtk::PositionType, w: f32, h: f32, out: f32) -> Rect {
    // It comes away from the edge first and spreads along it after, and
    // goes back the other way round.
    let spread = out - 0.24 * (std::f32::consts::PI * out.clamp(0.0, 1.0)).sin();
    let mix = |a: f32, b: f32, t: f32| a.min(b) + (b - a.min(b)) * t;
    if at == gtk::PositionType::Top {
        let wide = mix(LONG, w, spread);
        Rect::new((w - wide) / 2.0, 0.0, wide, mix(DEEP_TOP, h, out))
    } else {
        let (wide, high) = (mix(DEEP, w, out), mix(LONG, h, spread));
        let x = if at == gtk::PositionType::Right { w - wide } else { 0.0 };
        Rect::new(x, (h - high) / 2.0, wide, high)
    }
}

/// The same as it is drawn: on past the window's edge, and round at its free
/// corners.
fn glass(at: gtk::PositionType, r: Rect, out: f32) -> gsk::RoundedRect {
    let round = ROUND.0 + (ROUND.1 - ROUND.0) * out.clamp(0.0, 1.0);
    let (free, none) = (graphene::Size::new(round, round), graphene::Size::zero());
    let (r, [a, b, c, d]) = match at {
        gtk::PositionType::Top => (Rect::new(r.x, r.y - PAST, r.w, r.h + PAST), [none, none, free, free]),
        gtk::PositionType::Right => (Rect::new(r.x, r.y, r.w + PAST, r.h), [free, none, none, free]),
        _ => (Rect::new(r.x - PAST, r.y, r.w + PAST, r.h), [none, free, free, none]),
    };
    gsk::RoundedRect::new(graphene::Rect::new(r.x, r.y, r.w, r.h), a, b, c, d)
}

/// The least room a drawer asks for: its handle's, which is drawn in it. One
/// that has nothing in it yet would have the handle cut short.
fn least(at: gtk::PositionType, orientation: gtk::Orientation) -> f32 {
    match (at == gtk::PositionType::Top, orientation == gtk::Orientation::Horizontal) {
        (true, true) | (false, false) => LONG,
        (true, false) => DEEP_TOP,
        (false, true) => DEEP,
    }
}

mod imp {
    use super::*;

    pub(crate) struct Morph {
        pub(super) at: Cell<gtk::PositionType>,
        /// 0 the handle, 1 the drawer, and a little past that.
        pub(super) out: Cell<f32>,
        pub(super) open: Cell<bool>,
        /// How much of the handle is there.
        pub(super) rest: Cell<f64>,
        pub(super) grip: gtk::Box,
        pub(super) content: OnceCell<gtk::Widget>,
        pub(super) film: OnceCell<adw::SpringAnimation>,
        pub(super) told: RefCell<Vec<Box<dyn Fn()>>>,
    }

    impl Default for Morph {
        fn default() -> Self {
            Self {
                at: Cell::new(gtk::PositionType::Left),
                out: Cell::new(0.0),
                open: Cell::new(false),
                rest: Cell::new(1.0),
                grip: gtk::Box::new(gtk::Orientation::Vertical, 0),
                content: OnceCell::new(),
                film: OnceCell::new(),
                told: RefCell::default(),
            }
        }
    }

    #[glib::object_subclass]
    impl ObjectSubclass for Morph {
        const NAME: &'static str = "HylkiHoloMorph";
        type Type = super::Morph;
        type ParentType = gtk::Widget;
    }

    impl ObjectImpl for Morph {
        fn dispose(&self) {
            while let Some(child) = self.obj().first_child() {
                child.unparent();
            }
        }
    }

    impl Morph {
        /// What is in the drawer, as far as it is out, and the line on the
        /// handle.
        fn snapshot_inside(&self, snapshot: &gtk::Snapshot) {
            let obj = self.obj();
            let (w, h) = (obj.width() as f32, obj.height() as f32);
            let (at, out) = (self.at.get(), self.out.get());
            if let Some(content) = self.content.get().filter(|c| c.is_child_visible()) {
                if out == 1.0 {
                    obj.snapshot_child(content, snapshot);
                } else {
                    let r = plate(at, w, h, out);
                    let round = ROUND.0 + (ROUND.1 - ROUND.0) * out.clamp(0.0, 1.0);
                    snapshot.push_rounded_clip(&gsk::RoundedRect::from_rect(graphene::Rect::new(r.x, r.y, r.w, r.h), round));
                    snapshot.push_opacity(f64::from(smooth(0.30, 0.92, out)));
                    snapshot.save();
                    // It comes along with the free edge, a little smaller at
                    // first.
                    let (free, mid) = match at {
                        gtk::PositionType::Top => ((w / 2.0, h), (r.x + r.w / 2.0, r.h)),
                        gtk::PositionType::Right => ((0.0, h / 2.0), (r.x, r.y + r.h / 2.0)),
                        _ => ((w, h / 2.0), (r.w, r.y + r.h / 2.0)),
                    };
                    let size = 0.90 + 0.10 * out;
                    snapshot.translate(&graphene::Point::new(mid.0 - free.0 * size, mid.1 - free.1 * size));
                    snapshot.scale(size, size);
                    obj.snapshot_child(content, snapshot);
                    snapshot.restore();
                    snapshot.pop();
                    snapshot.pop();
                }
            }
            let line = 1.0 - smooth(0.05, 0.62, out);
            if line > 0.0 {
                snapshot.push_opacity(f64::from(line));
                obj.snapshot_child(&self.grip, snapshot);
                snapshot.pop();
            }
        }
    }

    impl WidgetImpl for Morph {
        fn request_mode(&self) -> gtk::SizeRequestMode {
            self.content.get().map_or(gtk::SizeRequestMode::ConstantSize, |c| c.request_mode())
        }

        fn measure(&self, orientation: gtk::Orientation, for_size: i32) -> (i32, i32, i32, i32) {
            let Some(content) = self.content.get() else { return (0, 0, -1, -1) };
            let (min, nat, _, _) = content.measure(orientation, for_size);
            (min, nat.max(least(self.at.get(), orientation) as i32), -1, -1)
        }

        fn size_allocate(&self, width: i32, height: i32, _baseline: i32) {
            let place = |child: &gtk::Widget, r: Rect| {
                let (min_w, min_h) = (child.measure(gtk::Orientation::Horizontal, -1).0, child.measure(gtk::Orientation::Vertical, -1).0);
                let to = gsk::Transform::new().translate(&graphene::Point::new(r.x, r.y));
                child.allocate((r.w.round() as i32).max(min_w), (r.h.round() as i32).max(min_h), -1, Some(to));
            };
            let (at, out) = (self.at.get(), self.out.get());
            let r = plate(at, width as f32, height as f32, out);
            // The line goes out with the free edge, growing as that does.
            let grown = out.clamp(0.0, 1.0);
            let far = |deep: f32, whole: f32| GRIP_AT + (whole - deep).max(0.0);
            let long = |whole: f32| GRIP.0 + (whole * 0.5 - GRIP.0).max(0.0) * grown;
            place(self.grip.upcast_ref(), match at {
                gtk::PositionType::Top => {
                    let long = long(r.w);
                    Rect::new(r.x + (r.w - long) / 2.0, far(DEEP_TOP, r.h) - 2.0, long, GRIP.1)
                }
                _ => {
                    let (long, far) = (long(r.h), far(DEEP, r.w));
                    let x = if at == gtk::PositionType::Right { width as f32 - far - GRIP.1 } else { far };
                    Rect::new(x, r.y + (r.h - long) / 2.0, GRIP.1, long)
                }
            });
            if let Some(content) = self.content.get().filter(|c| c.is_child_visible()) {
                content.allocate(width, height, -1, None);
            }
        }

        fn snapshot(&self, snapshot: &gtk::Snapshot) {
            // Not the widget's own opacity: GTK would draw it apart then,
            // where there is nothing under the glass.
            let there = self.obj().there();
            if there <= 0.0 {
                return;
            }
            let (at, out) = (self.at.get(), self.out.get());
            let r = plate(at, self.obj().width() as f32, self.obj().height() as f32, out);
            let glass = glass(at, r, out);
            frost::frosted(snapshot, &glass, there, || {
                snapshot.push_rounded_clip(&glass);
                snapshot.append_color(&TINT, glass.bounds());
                snapshot.pop();
                snapshot.append_border(&glass, &[1.0; 4], &[LINE; 4]);
                self.snapshot_inside(snapshot);
            });
        }

        /// As the handle it leaves the pointer to the button that is there.
        fn contains(&self, x: f64, y: f64) -> bool {
            let obj = self.obj();
            (self.open.get() || self.out.get() > 0.0)
                && plate(self.at.get(), obj.width() as f32, obj.height() as f32, self.out.get()).contains(x as f32, y as f32)
        }
    }
}

glib::wrapper! {
    pub(crate) struct Morph(ObjectSubclass<imp::Morph>)
        @extends gtk::Widget;
}

impl Morph {
    pub(super) fn new(content: &impl IsA<gtk::Widget>, at: gtk::PositionType) -> Self {
        let this: Self = glib::Object::new();
        let imp = this.imp();
        imp.at.set(at);
        imp.grip.add_css_class("holo-grip");
        imp.grip.set_can_target(false);
        imp.grip.set_parent(&this);
        let content = content.clone().upcast::<gtk::Widget>();
        content.insert_before(&this, Some(&imp.grip));
        content.set_child_visible(false);
        content.set_can_target(false);
        let _ = imp.content.set(content);
        let weak = this.downgrade();
        let target = adw::CallbackAnimationTarget::new(move |out| {
            if let Some(this) = weak.upgrade() {
                this.set_out(out as f32);
            }
        });
        let film = adw::SpringAnimation::new(&this, 0.0, 1.0, adw::SpringParams::new(OUT.0, 1.0, OUT.1), target);
        film.set_epsilon(0.001);
        let _ = imp.film.set(film);
        this
    }

    pub(super) fn content(&self) -> Option<&gtk::Widget> {
        self.imp().content.get()
    }

    pub(super) fn is_open(&self) -> bool {
        self.imp().open.get()
    }

    pub(super) fn set_open(&self, open: bool) {
        let imp = self.imp();
        if imp.open.replace(open) == open {
            return;
        }
        if let Some(film) = imp.film.get() {
            // On from where it is, as fast as it goes.
            let moving = film.state() == adw::AnimationState::Playing;
            let speed = if moving { film.velocity() } else { 0.0 };
            let (calm, stiff) = if open { OUT } else { BACK };
            film.set_spring_params(&adw::SpringParams::new(calm, 1.0, stiff));
            film.set_value_from(f64::from(imp.out.get()));
            film.set_value_to(if open { 1.0 } else { 0.0 });
            film.set_initial_velocity(speed);
            film.play();
        }
        for tell in imp.told.borrow().iter() {
            tell();
        }
    }

    /// How far it is out, 0 to 1 and a little past that.
    pub(super) fn how_far(&self) -> f32 {
        self.imp().out.get()
    }

    /// Where the glass is on `stage` by now.
    pub(super) fn plate_on(&self, stage: &gtk::Widget) -> Option<Rect> {
        let at = self.compute_bounds(stage)?;
        let r = plate(self.imp().at.get(), at.width(), at.height(), self.how_far());
        Some(Rect::new(at.x() + r.x, at.y() + r.y, r.w, r.h))
    }

    /// `then` hears whenever it is sent out or back.
    pub(super) fn connect_turned(&self, then: impl Fn() + 'static) {
        self.imp().told.borrow_mut().push(Box::new(then));
    }

    /// How much of the handle is there. The drawer is always all there.
    pub(super) fn set_rest(&self, rest: f64) {
        if self.imp().rest.replace(rest) != rest {
            self.queue_draw();
        }
    }

    /// How much of all of it is there.
    fn there(&self) -> f64 {
        let imp = self.imp();
        let rest = imp.rest.get();
        rest + (1.0 - rest) * f64::from(imp.out.get().clamp(0.0, 1.0))
    }

    fn set_out(&self, out: f32) {
        let imp = self.imp();
        let out = if out < 0.0005 { 0.0 } else { out };
        imp.out.set(out);
        if let Some(content) = imp.content.get() {
            let there = imp.open.get() || out > 0.0;
            if content.is_child_visible() != there {
                content.set_child_visible(there);
            }
            // A click meant for the handle is not for what comes up there.
            content.set_can_target(imp.open.get() && out > 0.85);
        }
        self.queue_allocate();
        self.queue_draw();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const EDGES: [gtk::PositionType; 3] = [gtk::PositionType::Left, gtk::PositionType::Right, gtk::PositionType::Top];

    /// It is the handle at one end of the way and the drawer at the other,
    /// and holds on to its edge in between.
    #[test]
    fn the_plate_grows_from_the_handle_into_the_drawer() {
        for at in EDGES {
            let (w, h) = (300.0, 640.0);
            assert_eq!(plate(at, w, h, 1.0), Rect::new(0.0, 0.0, w, h));
            let mut was = plate(at, w, h, 0.0);
            assert_eq!(was.w.max(was.h), LONG);
            for step in 1..=50 {
                let r = plate(at, w, h, step as f32 / 50.0);
                let past = if at == gtk::PositionType::Top { r.w - was.w } else { r.h - was.h };
                assert!(past > -1.5, "{at:?} {step}");
                match at {
                    gtk::PositionType::Top => assert_eq!(r.y, 0.0),
                    gtk::PositionType::Right => assert!((r.x + r.w - w).abs() < 1e-3),
                    _ => assert_eq!(r.x, 0.0),
                }
                was = r;
            }
        }
    }

    /// The button lies where the plate is drawn as a handle.
    #[test]
    fn the_handle_is_at_the_middle_of_its_edge() {
        let r = handle_place(gtk::PositionType::Right, 1400, 900);
        assert_eq!((r.x(), r.y(), r.width(), r.height()), (1370, 370, 30, 160));
        let r = handle_place(gtk::PositionType::Top, 1400, 900);
        assert_eq!((r.x(), r.y(), r.width(), r.height()), (620, 0, 160, 26));
    }

    /// A drawer with nothing in it yet still has room for the whole handle.
    #[test]
    fn an_empty_drawer_leaves_the_handle_whole() {
        for at in EDGES {
            let (w, h) = (least(at, gtk::Orientation::Horizontal), least(at, gtk::Orientation::Vertical));
            let (empty, full) = (plate(at, w, h, 0.0), plate(at, 300.0, 640.0, 0.0));
            assert_eq!((empty.w, empty.h), (full.w, full.h), "{at:?}");
        }
    }

    /// A drawer smaller than its handle does not turn it inside out.
    #[test]
    fn a_small_drawer_is_no_larger_than_its_room() {
        for at in EDGES {
            for out in [0.0, 0.5, 1.0] {
                let r = plate(at, 20.0, 90.0, out);
                assert!(r.w <= 20.0 && r.h <= 90.0 && r.w > 0.0 && r.h > 0.0);
            }
        }
    }
}
