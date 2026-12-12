//! The frame of the panel on the window's right, which holds the day panel
//! (#715) or the task panel (#783): its left edge is a drag handle, and both
//! panels are as wide as it was last dragged to.

use gtk::prelude::*;

use crate::calendar::prefs::CalendarPrefs;

/// The narrowest and widest the panel is dragged to.
const MIN_WIDTH: i32 = 260;
const MAX_WIDTH: i32 = 640;

/// `child` behind an edge that makes it wider or narrower, as the mail
/// panes' dividers do.
pub(crate) fn frame(child: &impl IsA<gtk::Widget>) -> gtk::Box {
    let root = gtk::Box::new(gtk::Orientation::Horizontal, 0);
    root.add_css_class("calendar-day-panel");
    let edge = gtk::Box::new(gtk::Orientation::Horizontal, 0);
    edge.add_css_class("calendar-day-panel-edge");
    edge.set_cursor_from_name(Some("col-resize"));
    edge.append(&gtk::Separator::new(gtk::Orientation::Vertical));
    root.append(&edge);
    let column = child.clone().upcast::<gtk::Widget>();
    column.set_width_request(CalendarPrefs::load().day_panel_width.clamp(MIN_WIDTH, MAX_WIDTH));
    // Measured on the window's surface, not on the edge: the edge moves
    // as the panel widens, and offsets taken from it would chase their
    // own tail.
    let drag = gtk::GestureDrag::new();
    let start = std::rc::Rc::new(std::cell::Cell::new((0, 0.0)));
    let surface_x = |g: &gtk::GestureDrag| g.current_event().and_then(|e| e.position()).map(|(x, _)| x);
    let (c, st) = (column.clone(), start.clone());
    drag.connect_drag_begin(move |g, _, _| {
        if let Some(x) = surface_x(g) {
            st.set((c.width(), x));
        }
    });
    let (c, st) = (column.clone(), start);
    drag.connect_drag_update(move |g, _, _| {
        let Some(x) = surface_x(g) else {
            return;
        };
        let (width, from) = st.get();
        c.set_width_request((width + (from - x) as i32).clamp(MIN_WIDTH, MAX_WIDTH));
    });
    let c = column.clone();
    drag.connect_drag_end(move |_, _, _| {
        let width = c.width_request();
        CalendarPrefs::update(|p| p.day_panel_width = width);
    });
    edge.add_controller(drag);
    root.append(&column);
    root
}
