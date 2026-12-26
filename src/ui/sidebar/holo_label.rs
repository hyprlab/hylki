//! The name beside Holo Mode's icon in the account rail (see `hang_label` in
//! `account_rail`), which says that the mode is loading for as long as it
//! does. One text fades into the other in the same bubble, and that grows or
//! shrinks along with them.

use std::cell::{Cell, RefCell};
use std::rc::{Rc, Weak};

use adw::prelude::*;

use super::account_rail::{draw_hover_shape, hang_label, label_body};
use super::holo_icon::is_coming;
use crate::i18n::i18n;

const CHANGE_MS: f64 = 220.0;
/// A frame counts for this much of it at most: the window is held up as the
/// mode sets out, and one text would jump to the other then.
const LONGEST_FRAME_MS: f64 = 34.0;
const LEAVE_MS: u32 = 160;

struct HoloLabel {
    pop: gtk::Popover,
    shape: gtk::DrawingArea,
    /// The name, and what it says while the mode loads.
    texts: [gtk::Label; 2],
    /// How far it is from the first text to the second, 0 to 1, and which of
    /// them it is to come to.
    part: Rc<Cell<f64>>,
    goal: Cell<f64>,
    changes: Cell<bool>,
    /// It is fading out, and nothing is to cut that short.
    leaves: Cell<bool>,
}

thread_local! {
    /// The rail is built anew on every pick, and the floating sidebar has
    /// one too.
    static LABELS: RefCell<Vec<Weak<HoloLabel>>> = const { RefCell::new(Vec::new()) };
}

/// Name Holo Mode's `row` in the rail while the pointer is on it.
pub(super) fn hang_holo_label(row: &gtk::ListBoxRow) {
    let name = i18n("Holo Mode");
    row.update_property(&[gtk::accessible::Property::Label(&name)]);
    let texts = [name, i18n("Loading…")].map(|text| {
        let label = gtk::Label::new(Some(&text));
        label.add_css_class("caption-heading");
        label.set_halign(gtk::Align::Start);
        label
    });
    // In one place, as wide as the wider: a popover that changed its size
    // would be placed anew for every frame.
    let place = gtk::Grid::new();
    place.set_direction(gtk::TextDirection::Ltr);
    texts.iter().for_each(|label| place.attach(label, 0, 0, 1, 1));
    let body = label_body();
    body.append(&place);

    let part = Rc::new(Cell::new(0.0));
    let (of, on) = (texts.clone(), part.clone());
    let draw = move |area: &gtk::DrawingArea, cr: &gtk::cairo::Context, w: i32, h: i32| {
        let [name, loading] = [&of[0], &of[1]].map(|label| f64::from(label.width()));
        let short = f64::from(place.width()) - (name + (loading - name) * even(on.get()));
        draw_hover_shape(area, cr, w - short.round() as i32, h);
    };
    let itself: Rc<RefCell<Weak<HoloLabel>>> = Rc::default();
    let me = itself.clone();
    let (pop, shape) = hang_label(row, &body, draw, true, move |pop| {
        // The mode comes up over the window, and the pointer is off the icon
        // then without having moved.
        match me.borrow().upgrade().filter(|l| is_coming() || l.leaves.get()) {
            Some(label) => label.leave(),
            None => pop.popdown(),
        }
    });
    let label = Rc::new(HoloLabel { pop, shape, texts, part, goal: Cell::default(), changes: Cell::default(), leaves: Cell::default() });
    label.say(is_coming());
    itself.replace(Rc::downgrade(&label));
    LABELS.with_borrow_mut(|labels| {
        labels.retain(|l| l.strong_count() > 0);
        labels.push(Rc::downgrade(&label));
    });
    // It lives as long as the row it names.
    row.connect_destroy(move |_| label.goal.set(0.0));
}

/// Eased at both ends.
fn even(part: f64) -> f64 {
    part * part * (3.0 - 2.0 * part)
}

fn each(f: impl Fn(&Rc<HoloLabel>)) {
    let labels: Vec<_> = LABELS.with_borrow(|labels| labels.iter().filter_map(Weak::upgrade).collect());
    labels.iter().for_each(f);
}

/// Say that the mode is loading, or its name again.
pub(super) fn say_loading(on: bool) {
    each(|label| label.say(on));
}

/// The mode is there: go out of its way.
pub(super) fn leave() {
    each(HoloLabel::leave);
}

impl HoloLabel {
    fn show(&self, part: f64) {
        self.part.set(part);
        self.texts[0].set_opacity(1.0 - even(part));
        self.texts[1].set_opacity(even(part));
        self.shape.queue_draw();
    }

    fn say(self: &Rc<Self>, loading: bool) {
        let goal = if loading { 1.0 } else { 0.0 };
        if self.leaves.get() {
            return;
        }
        self.goal.set(goal);
        if !self.pop.is_visible() || !self.pop.settings().is_gtk_enable_animations() {
            self.show(goal);
            return;
        }
        if self.changes.replace(true) {
            return;
        }
        let (me, last) = (Rc::downgrade(self), Cell::new(None));
        self.shape.add_tick_callback(move |_, clock| {
            let Some(label) = me.upgrade() else { return gtk::glib::ControlFlow::Break };
            let now = clock.frame_time();
            let ms = last.replace(Some(now)).map_or(0.0, |then: i64| (now - then) as f64 / 1000.0);
            let step = ms.clamp(0.0, LONGEST_FRAME_MS) / CHANGE_MS;
            let (part, goal) = (label.part.get(), label.goal.get());
            label.show(if goal > part { (part + step).min(goal) } else { (part - step).max(goal) });
            let done = label.part.get() == goal;
            label.changes.set(!done);
            if done { gtk::glib::ControlFlow::Break } else { gtk::glib::ControlFlow::Continue }
        });
    }

    fn leave(self: &Rc<Self>) {
        if !self.pop.is_visible() {
            self.say(is_coming());
            return;
        }
        if self.leaves.replace(true) {
            return;
        }
        let target = adw::PropertyAnimationTarget::new(&self.pop, "opacity");
        let away = adw::TimedAnimation::new(&self.shape, 1.0, 0.0, LEAVE_MS, target);
        away.set_easing(adw::Easing::EaseOutQuad);
        let me = Rc::downgrade(self);
        away.connect_done(move |_| {
            let Some(label) = me.upgrade() else { return };
            label.pop.popdown();
            label.pop.set_opacity(1.0);
            label.leaves.set(false);
            label.say(is_coming());
        });
        away.play();
    }
}
