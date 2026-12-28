//! The pointer on the stage beside the sheet and its controls: what it points
//! at, what a click opens, and the menu of a card.

use std::rc::Rc;

use gtk::prelude::*;
use gtk::{gdk, graphene};

use crate::ui::context_menu::hold_for_menu;

use super::scene::Key;
use super::{HoloEvent, HoloStage, State};

impl HoloStage {
    pub(super) fn wire_area(&self, area: &impl IsA<gtk::Widget>) {
        let motion = gtk::EventControllerMotion::new();
        let weak = Rc::downgrade(&self.0);
        let hover = move |at| {
            if let Some(inner) = weak.upgrade() {
                HoloStage(inner).hover(at);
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
        self.wire_menu(area);
        self.wire_wheel(area);
        self.wire_drag(area);
    }

    fn hover(&self, at: Option<(f64, f64)>) {
        // The card whose menu is open stays as it was pointed at.
        if self.0.menu_up.get() || self.hover_wall(at) || self.hover_list(at) {
            return;
        }
        let layout = self.layout();
        let front = self.0.scene.borrow().front();
        // Not while sheets pass under a pointer that stands still.
        let still = self.0.scene.borrow().front_settled();
        let key = at.filter(|_| still).and_then(|(x, y)| self.0.scene.borrow().pick(&layout, x as f32, y as f32));
        if key != self.0.over.get() {
            self.0.over.set(key);
            let key = key.filter(|k| Some(*k) != front && !self.writing());
            self.point(key.is_some());
            self.wake();
        }
    }

    /// A right click on a card, or a finger held on it, opens the menu its
    /// row has in the window.
    fn wire_menu(&self, area: &impl IsA<gtk::Widget>) {
        let click = gtk::GestureClick::new();
        click.set_button(gdk::BUTTON_SECONDARY);
        let weak = Rc::downgrade(&self.0);
        click.connect_pressed(move |click, _, x, y| {
            let Some(this) = weak.upgrade().filter(|i| i.state.get() == State::On).map(HoloStage) else { return };
            if this.0.drawer_open() {
                this.close_drawers();
                return;
            }
            if this.writing() {
                return;
            }
            let Some((key, over)) = this.card_at(x, y).zip(click.widget()) else { return };
            // Or the window's own menu comes with it, at the top of the room.
            click.set_state(gtk::EventSequenceState::Claimed);
            this.open_menu(key, &over, x, y);
        });
        hold_for_menu(area, &click);
        area.add_controller(click);
    }

    /// The message whose tile, slip or sheet is at a point.
    fn card_at(&self, x: f64, y: f64) -> Option<Key> {
        let inner = &self.0;
        let wall = inner.wall.borrow();
        if wall.shows() {
            let on = wall.pick(&self.layout(), &self.plan(), x as f32, y as f32).filter(|_| wall.is_up())?;
            return wall.key_at(on);
        }
        if self.list_shows() {
            let on = self.slip_at(x, y).filter(|_| self.list_up())?;
            return wall.key_at(on);
        }
        inner.scene.borrow().pick(&self.layout(), x as f32, y as f32)
    }

    fn open_menu(&self, key: Key, over: &gtk::Widget, x: f64, y: f64) {
        let point = graphene::Point::new(x as f32, y as f32);
        let Some(at) = over.root().and_then(|root| over.compute_point(&root, &point)) else { return };
        let at = (f64::from(at.x()), f64::from(at.y()));
        self.hover(Some((x, y)));
        self.0.menu_up.set(true);
        self.emit(HoloEvent::Menu(key, at));
    }

    /// Have the message `key` in front with the reader on it, out of the wall
    /// and the list. Whether it is; else it is on its way there, and
    /// `HoloEvent::Settled` tells when.
    pub(crate) fn turn_to(&self, key: Key) -> bool {
        let inner = &self.0;
        let hidden = self.wall_up() || (self.list_up() && !self.column().split);
        let there = {
            let scene = inner.scene.borrow();
            scene.front() == Some(key) && scene.front_settled()
        };
        if there && !hidden {
            return true;
        }
        let at = inner.wall.borrow().place_of(key);
        match at {
            Some(at) if self.wall_up() => self.pick_tile(at),
            Some(at) if hidden => self.pick_slip(at),
            _ => self.emit(HoloEvent::Open(key)),
        }
        false
    }

    /// It has gone, or there is none.
    pub(crate) fn menu_closed(&self) {
        if self.0.menu_up.replace(false) {
            self.hover(None);
        }
    }
}
