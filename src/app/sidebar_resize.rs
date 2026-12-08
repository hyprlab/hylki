//! The docked sidebar's edge (#769): dragged, it makes the sidebar wider
//! than its usual width, never narrower, and the width is kept across
//! restarts. The floating sidebar follows it, but has no edge of its own,
//! and in the phone layout keeps the usual width.

use std::cell::Cell;
use std::rc::Rc;

use adw::prelude::*;

use crate::config;

use super::model::AppModel;
use super::window::panes_floor;
use super::AppModelWidgets;

/// The handle's width, half over the sidebar and half over the panes, as
/// a pane divider's is.
const HANDLE_WIDTH: i32 = 6;

/// The pointer across the window, from a point on the handle as it is now.
/// The drag's own offsets are measured from the handle, which moves with
/// the edge it drags, so each step would count the last one's move again.
fn across(handle: &gtk::Widget, x: f64, y: f64) -> Option<f64> {
    let root = handle.root()?;
    handle
        .compute_point(&root, &gtk::graphene::Point::new(x as f32, y as f32))
        .map(|p| f64::from(p.x()))
}

/// Set the docked and the floating sidebar's width. The handle is only up
/// outside the phone layout, where the two are the same.
fn set_width(split: &adw::OverlaySplitView, peek: &adw::OverlaySplitView, width: f64) {
    for s in [peek, split] {
        s.set_min_sidebar_width(width);
        s.set_max_sidebar_width(width);
    }
}

impl AppModel {
    /// Put a handle on the docked sidebar's edge. The sidebar's split view
    /// moves into an overlay that carries it.
    pub(super) fn init_sidebar_resize(&self, widgets: &AppModelWidgets) {
        let split = widgets.sidebar_split.clone();
        let peek = widgets.peek_split.clone();
        let stack = widgets.content_stack.clone();
        let extra = self.sidebar_extra.clone();

        peek.set_content(gtk::Widget::NONE);
        let overlay = gtk::Overlay::new();
        overlay.set_child(Some(&split));
        peek.set_content(Some(&overlay));

        let handle = gtk::Box::new(gtk::Orientation::Horizontal, 0);
        handle.set_cursor_from_name(Some("col-resize"));
        handle.set_visible(false);
        overlay.add_overlay(&handle);
        overlay.connect_get_child_position(|overlay, _| {
            let split = overlay.child().and_downcast::<adw::OverlaySplitView>()?;
            let edge = split.sidebar()?.width();
            Some(gtk::gdk::Rectangle::new(
                edge - HANDLE_WIDTH / 2,
                0,
                HANDLE_WIDTH,
                overlay.height(),
            ))
        });

        // Only the expanded docked sidebar has an edge: not the rail, not
        // halfway through folding to it, and not the phone's, which is
        // hidden for the drawer. Outside the phone layout the floating
        // sidebar is as wide as the expanded docked one. A drag sets the
        // two one after the other, and hiding the handle would end it.
        let dragging = Rc::new(Cell::new(false));
        let sync = {
            let (handle, peek, dragging) = (handle.clone(), peek.clone(), dragging.clone());
            move |split: &adw::OverlaySplitView| {
                if dragging.get() {
                    return;
                }
                handle.set_visible(
                    split.shows_sidebar()
                        && !split.is_collapsed()
                        && (split.max_sidebar_width() - peek.max_sidebar_width()).abs() < 0.5,
                );
            }
        };
        {
            let sync = sync.clone();
            split.connect_max_sidebar_width_notify(move |s| sync(s));
        }
        {
            let sync = sync.clone();
            split.connect_show_sidebar_notify(move |s| sync(s));
        }
        {
            let sync = sync.clone();
            split.connect_collapsed_notify(move |s| sync(s));
        }
        {
            let (sync, split) = (sync.clone(), split.downgrade());
            peek.connect_max_sidebar_width_notify(move |_| {
                if let Some(split) = split.upgrade() {
                    sync(&split);
                }
            });
        }
        sync(&split);

        let drag = gtk::GestureDrag::new();
        let pressed_at = Rc::new(Cell::new(0.0));
        let start = Rc::new(Cell::new(0.0));
        // The usual width: the handle is up only on the expanded sidebar,
        // which is that and the extra.
        let usual = {
            let (split, extra) = (split.clone(), extra.clone());
            move || split.max_sidebar_width() - extra.get()
        };
        let floor = Rc::new(Cell::new(0.0));
        {
            let (pressed_at, start, split, floor, usual) =
                (pressed_at.clone(), start.clone(), split.clone(), floor.clone(), usual.clone());
            drag.connect_drag_begin(move |g, x, y| {
                let Some(at) = g.widget().and_then(|h| across(&h, x, y)) else {
                    g.set_state(gtk::EventSequenceState::Denied);
                    return;
                };
                g.set_state(gtk::EventSequenceState::Claimed);
                pressed_at.set(at);
                start.set(split.max_sidebar_width());
                floor.set(usual());
            });
        }
        {
            let (start, split, peek, extra, dragging) = (
                start.clone(),
                split.clone(),
                peek.clone(),
                extra.clone(),
                dragging.clone(),
            );
            drag.connect_drag_update(move |g, dx, dy| {
                let Some((x, y)) = g.start_point() else {
                    return;
                };
                let Some(now) = g.widget().and_then(|h| across(&h, x + dx, y + dy)) else {
                    return;
                };
                let usual = floor.get();
                // No wider than leaves the panes their floor: past that the
                // window would fold the sidebar to its rail mid-drag.
                let room = f64::from(split.width() - panes_floor(&stack));
                let width = (start.get() + (now - pressed_at.get()))
                    .round()
                    .min(room)
                    .max(usual);
                if (width - split.max_sidebar_width()).abs() >= 0.5 {
                    extra.set(width - usual);
                    dragging.set(true);
                    set_width(&split, &peek, width);
                    dragging.set(false);
                }
            });
        }
        {
            let (start, split, extra) = (start.clone(), split.clone(), extra.clone());
            // A press that never moved (half of a double click) saves nothing.
            drag.connect_drag_end(move |_, _, _| {
                if (split.max_sidebar_width() - start.get()).abs() >= 0.5 {
                    config::save_sidebar_extra_width(extra.get().round() as i32);
                }
            });
        }
        // A double click puts the usual width back.
        let click = gtk::GestureClick::new();
        click.connect_pressed(move |g, n, _, _| {
            if n == 2 {
                g.set_state(gtk::EventSequenceState::Claimed);
                let width = usual();
                extra.set(0.0);
                dragging.set(true);
                set_width(&split, &peek, width);
                dragging.set(false);
                config::save_sidebar_extra_width(0);
            }
        });
        // One group: the drag claiming the press must not deny the double
        // click on the same handle.
        click.group_with(&drag);
        handle.add_controller(drag);
        handle.add_controller(click);
    }
}
