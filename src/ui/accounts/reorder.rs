//! Dragging the rows of a list into another order: the accounts, the tags
//! and the filters.

use std::cell::Cell;
use std::rc::Rc;

use adw::prelude::*;
use relm4::prelude::*;

use super::{AccountsInput, AccountsWindow};

/// Let `row`, at `pos` in its list, be dragged onto another row of the list
/// and take one dropped on it. `moved` makes the message for a drop, from
/// the position the dragged row had and the one it was dropped on.
pub(super) fn add_reorder(
    row: &impl IsA<gtk::Widget>,
    pos: usize,
    sender: &ComponentSender<AccountsWindow>,
    moved: fn(usize, usize) -> AccountsInput,
) {
    let drag = gtk::DragSource::new();
    drag.set_actions(gtk::gdk::DragAction::MOVE);
    let from = pos as u32;
    drag.connect_prepare(move |_, _, _| {
        Some(gtk::gdk::ContentProvider::for_value(&from.to_value()))
    });
    row.add_controller(drag);

    let drop = gtk::DropTarget::new(gtk::glib::Type::U32, gtk::gdk::DragAction::MOVE);
    let input = sender.input_sender().clone();
    drop.connect_drop(move |_, value, _, _| {
        if let Ok(from) = value.get::<u32>() {
            let _ = input.send(moved(from as usize, pos));
            true
        } else {
            false
        }
    });
    row.add_controller(drop);
}

/// How close to the top or bottom of the page a dragged row makes it scroll,
/// in pixels, and how fast it goes at the very edge, in pixels a second.
const EDGE: f64 = 60.0;
const EDGE_SPEED: f64 = 900.0;

/// Scroll the page `list` is on while a row is held near its top or bottom,
/// so that a row can be dragged past what is on screen. GTK does not do this
/// for a list box.
pub(super) fn scroll_at_edges(list: &gtk::ListBox) {
    let motion = gtk::DropControllerMotion::new();
    // Where the pointer is on the page: it stays there as the list moves
    // under it, and no motion comes for that.
    let at = Rc::new(Cell::new(0.0));
    let running = Rc::new(Cell::new(false));
    let follow = move |motion: &gtk::DropControllerMotion, x: f64, y: f64| {
        let Some(list) = motion.widget() else { return };
        let Some(page) = list
            .ancestor(gtk::ScrolledWindow::static_type())
            .and_downcast::<gtk::ScrolledWindow>()
        else {
            return;
        };
        let point = gtk::graphene::Point::new(x as f32, y as f32);
        let Some(point) = list.compute_point(&page, &point) else {
            return;
        };
        at.set(f64::from(point.y()));
        if edge_speed(at.get(), f64::from(page.height())) == 0.0 || running.replace(true) {
            return;
        }
        let (at, running, motion) = (at.clone(), running.clone(), motion.downgrade());
        let last = Cell::new(None);
        page.add_tick_callback(move |page, clock| {
            let speed = edge_speed(at.get(), f64::from(page.height()));
            let held = motion.upgrade().is_some_and(|m| m.contains_pointer());
            if speed == 0.0 || !held {
                running.set(false);
                return gtk::glib::ControlFlow::Break;
            }
            let now = clock.frame_time();
            let secs = (now - last.replace(Some(now)).unwrap_or(now)) as f64 / 1_000_000.0;
            let adj = page.vadjustment();
            adj.set_value(adj.value() + speed * secs.min(0.1));
            gtk::glib::ControlFlow::Continue
        });
    };
    let enter = follow.clone();
    motion.connect_enter(move |m, x, y| enter(m, x, y));
    motion.connect_motion(follow);
    list.add_controller(motion);
}

/// How fast a page `height` tall scrolls with the pointer `y` from its top:
/// up is negative, 0 away from the edges.
fn edge_speed(y: f64, height: f64) -> f64 {
    // On a page too short for both edges, a middle is still left.
    let edge = EDGE.min(height / 4.0);
    if edge <= 0.0 {
        0.0
    } else if y < edge {
        -EDGE_SPEED * ((edge - y) / edge).min(1.0)
    } else if y > height - edge {
        EDGE_SPEED * ((y - (height - edge)) / edge).min(1.0)
    } else {
        0.0
    }
}

/// Move the item at `from` to `to`, the others closing up behind it. False,
/// with nothing changed, when it is there already or there is no such item.
pub(super) fn move_item<T>(items: &mut Vec<T>, from: usize, to: usize) -> bool {
    let to = to.min(items.len().saturating_sub(1));
    if from >= items.len() || from == to {
        return false;
    }
    let item = items.remove(from);
    items.insert(to, item);
    true
}

#[cfg(test)]
mod tests {
    use super::{edge_speed, move_item, EDGE_SPEED};

    fn moved(from: usize, to: usize) -> Option<String> {
        let mut items: Vec<char> = "abcd".chars().collect();
        move_item(&mut items, from, to).then(|| items.into_iter().collect())
    }

    #[test]
    fn an_item_takes_the_place_it_is_dropped_on() {
        assert_eq!(moved(3, 0).as_deref(), Some("dabc"));
        assert_eq!(moved(0, 2).as_deref(), Some("bcad"));
        assert_eq!(moved(0, 9).as_deref(), Some("bcda"));
    }

    #[test]
    fn a_drop_that_moves_nothing_changes_nothing() {
        assert_eq!(moved(1, 1), None);
        assert_eq!(moved(4, 0), None);
        assert_eq!(moved(3, 9), None);
        assert!(!move_item(&mut Vec::<char>::new(), 0, 0));
    }

    #[test]
    fn a_page_scrolls_only_near_its_edges_and_fastest_at_them() {
        assert_eq!(edge_speed(400.0, 800.0), 0.0);
        assert_eq!(edge_speed(0.0, 800.0), -EDGE_SPEED);
        assert_eq!(edge_speed(800.0, 800.0), EDGE_SPEED);
        assert!(edge_speed(770.0, 800.0) > 0.0 && edge_speed(770.0, 800.0) < EDGE_SPEED);
        assert_eq!(edge_speed(20.0, 40.0), 0.0);
        assert_eq!(edge_speed(0.0, 0.0), 0.0);
    }
}
