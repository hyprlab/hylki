//! The calendar on a phone (#728): the header keeps Today and the calendar's
//! buttons, the arrows go beside the title they change, and the views move
//! to a bar along the bottom edge, in reach of a thumb, as the GNOME HIG
//! puts a view switcher on a narrow window.

use adw::prelude::*;

#[derive(Clone)]
pub(super) struct PhoneBar {
    header: adw::HeaderBar,
    toggle: adw::ToggleGroup,
    nav: gtk::Box,
    title_row: gtk::Box,
    tasks: gtk::ToggleButton,
    bar: gtk::Box,
    view: adw::ToolbarView,
}

impl PhoneBar {
    pub(super) fn new(
        header: &adw::HeaderBar,
        toggle: &adw::ToggleGroup,
        nav: &gtk::Box,
        title_row: &gtk::Box,
        tasks: &gtk::ToggleButton,
        view: &adw::ToolbarView,
    ) -> Self {
        let bar = gtk::Box::new(gtk::Orientation::Horizontal, 6);
        bar.add_css_class("toolbar");
        view.add_bottom_bar(&bar);
        view.set_reveal_bottom_bars(false);
        Self {
            header: header.clone(),
            toggle: toggle.clone(),
            nav: nav.clone(),
            title_row: title_row.clone(),
            tasks: tasks.clone(),
            bar,
            view: view.clone(),
        }
    }

    pub(super) fn set(&self, on: bool) {
        if on == self.view.reveals_bottom_bars() {
            return;
        }
        if on {
            // Nothing in the middle: the month is in the title under it,
            // and the window's name would only crowd the buttons.
            self.header
                .set_title_widget(Some(&gtk::Box::new(gtk::Orientation::Horizontal, 0)));
            set_spacing(&self.header, 3);
            // With them the header was wider than a phone, and the page's
            // right edge was cut off.
            self.header.remove(&self.nav);
            self.title_row.append(&self.nav);
            self.toggle.set_hexpand(true);
            self.bar.append(&self.toggle);
        } else {
            set_spacing(&self.header, 6);
            self.title_row.remove(&self.nav);
            self.header.pack_start(&self.nav);
            self.bar.remove(&self.toggle);
            self.toggle.set_hexpand(false);
            self.header.set_title_widget(Some(&self.toggle));
        }
        // The panel it opens is left out on a phone.
        self.tasks.set_visible(!on);
        self.view.set_reveal_bottom_bars(on);
    }
}

/// The gap between a header's buttons, at each end. A phone's calendar
/// header has Today and four buttons beside the window's own, a little
/// closer together than a header sets them.
fn set_spacing(header: &adw::HeaderBar, spacing: i32) {
    let mut stack = vec![header.clone().upcast::<gtk::Widget>()];
    while let Some(w) = stack.pop() {
        if let Some(b) = w.downcast_ref::<gtk::Box>() {
            if b.has_css_class("start") || b.has_css_class("end") {
                b.set_spacing(spacing);
                continue;
            }
        }
        let mut c = w.first_child();
        while let Some(x) = c {
            c = x.next_sibling();
            stack.push(x);
        }
    }
}
