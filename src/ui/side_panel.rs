//! The frame of the panel on the window's right, which holds the day panel
//! (#715) or the task panel (#783): its left edge is a drag handle, and both
//! panels are as wide as it was last dragged to.

use adw::prelude::*;

use crate::calendar::prefs::CalendarPrefs;

/// The narrowest and widest the panel is dragged to.
const MIN_WIDTH: i32 = 260;
const MAX_WIDTH: i32 = 640;
/// What a floating panel leaves of the page beside it, to click to put it
/// away.
const FLOAT_MARGIN: i32 = 48;

/// The width from `widget`'s left edge to the window's right one. Not the
/// widget's own width: a docked panel holds the split at the panes' floor
/// and its own, so the split is laid out that wide even where the window is
/// narrower, and cut off at the window's edge.
pub(crate) fn room_right_of(widget: &impl IsA<gtk::Widget>, win: &impl IsA<gtk::Widget>) -> i32 {
    let x = widget
        .compute_point(win, &gtk::graphene::Point::zero())
        .map_or(0.0, |p| p.x());
    win.width() - x.round() as i32
}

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
    let (c, st, r) = (column.clone(), start, root.downgrade());
    drag.connect_drag_update(move |g, _, _| {
        let (Some(x), Some(root)) = (surface_x(g), r.upgrade()) else {
            return;
        };
        let (width, from) = st.get();
        let (floor, ceiling) = limits(&root, &c);
        c.set_width_request((width + (from - x) as i32).clamp(floor, ceiling.max(floor)));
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

/// How narrow and how wide the panel can be dragged: no narrower than the
/// page in it fits (the task panel's header with all its buttons), and no
/// wider than the window has room for, beside the panes at their floor
/// while docked. Wider, the window's controls would be cut off at its edge.
fn limits(root: &gtk::Box, column: &gtk::Widget) -> (i32, i32) {
    let page = column
        .downcast_ref::<gtk::Stack>()
        .and_then(gtk::Stack::visible_child)
        .unwrap_or_else(|| column.clone());
    let floor = page.measure(gtk::Orientation::Horizontal, -1).0.max(MIN_WIDTH);
    let split = root
        .ancestor(adw::OverlaySplitView::static_type())
        .and_downcast::<adw::OverlaySplitView>();
    let (Some(split), Some(win)) = (split, root.root()) else {
        return (floor, MAX_WIDTH);
    };
    let edge = root.width() - column.width();
    let room = room_right_of(&split, &win) - edge;
    let ceiling = if split.is_collapsed() {
        room - FLOAT_MARGIN
    } else {
        room - split.content().map_or(0, |c| c.measure(gtk::Orientation::Horizontal, -1).0)
    };
    (floor, ceiling.min(MAX_WIDTH))
}
