//! The day panel (#715): one day's hours down the right of the window,
//! beside the mail, Contacts or the attachments, with what is coming up
//! underneath. Settings hides the hours, leaving the list (#773). It is the calendar's own Day view, made
//! narrow: events are made, moved, opened and answered there the same way.
//! The app shows it anywhere but over the calendar itself.

use adw::prelude::*;
use chrono::{Duration, NaiveDate};
use relm4::prelude::*;

use super::agenda::Agenda;
use super::ctx::{long_day, Shared};
use super::grid::TimeGrid;
use super::{CalendarInput, CalendarOutput, CalendarPage};
use crate::i18n::{i18n, ni18n_f};

/// The narrowest and widest the panel is dragged to.
const MIN_WIDTH: i32 = 260;
const MAX_WIDTH: i32 = 640;
/// How often the panel looks for events that have ended, in seconds.
const TICK: u32 = 30;

#[derive(Clone)]
pub(crate) struct DayPanel {
    pub(crate) root: gtk::Box,
    header: adw::HeaderBar,
    title: gtk::Label,
    today: gtk::Button,
    pub(super) grid: TimeGrid,
    pub(super) agenda: Agenda,
}

impl DayPanel {
    pub(super) fn new(ctx: Shared, hour_h: f64, sender: &ComponentSender<CalendarPage>) -> DayPanel {
        let root = gtk::Box::new(gtk::Orientation::Horizontal, 0);
        root.add_css_class("calendar-day-panel");
        // The left edge is a handle: dragged, it makes the panel wider or
        // narrower, as the mail panes' dividers do.
        let edge = gtk::Box::new(gtk::Orientation::Horizontal, 0);
        edge.add_css_class("calendar-day-panel-edge");
        edge.set_cursor_from_name(Some("col-resize"));
        edge.append(&gtk::Separator::new(gtk::Orientation::Vertical));
        root.append(&edge);

        let header = adw::HeaderBar::new();
        header.add_css_class("flat");
        header.set_show_start_title_buttons(false);
        let title = gtk::Label::new(None);
        title.add_css_class("heading");
        title.set_ellipsize(gtk::pango::EllipsizeMode::End);
        header.set_title_widget(Some(&title));
        let nav = gtk::Box::new(gtk::Orientation::Horizontal, 0);
        nav.add_css_class("linked");
        for (icon, step, tip) in [
            ("go-previous-symbolic", -1, i18n("Previous Day")),
            ("go-next-symbolic", 1, i18n("Next Day")),
        ] {
            let b = gtk::Button::from_icon_name(icon);
            b.set_tooltip_text(Some(&tip));
            let s = sender.input_sender().clone();
            b.connect_clicked(move |_| {
                let _ = s.send(CalendarInput::PanelStep(step));
            });
            nav.append(&b);
        }
        header.pack_start(&nav);
        let today = gtk::Button::from_icon_name("x-office-calendar-symbolic");
        today.set_tooltip_text(Some(&i18n("Today")));
        let s = sender.input_sender().clone();
        today.connect_clicked(move |_| {
            let _ = s.send(CalendarInput::PanelToday);
        });
        header.pack_start(&today);
        let open = gtk::Button::from_icon_name("adw-external-link-symbolic");
        open.set_tooltip_text(Some(&i18n("Open in Calendar")));
        let s = sender.input_sender().clone();
        open.connect_clicked(move |_| {
            let _ = s.send(CalendarInput::PanelOpen);
        });
        header.pack_end(&open);
        // Always there, so events are added with the hours hidden too.
        let add = gtk::MenuButton::new();
        add.set_icon_name("list-add-symbolic");
        add.set_tooltip_text(Some(&i18n("New Event")));
        add.set_popover(Some(&super::quick_add_popover(sender, || CalendarInput::PanelNewEvent)));
        crate::ui::context_menu::sheet_on_phone(&add);
        header.pack_end(&add);

        let grid = TimeGrid::new(ctx.clone(), hour_h);
        grid.root.set_vexpand(true);
        // The header's title names the day already.
        grid.hide_days();
        let agenda = Agenda::compact(ctx);
        let coming = gtk::Label::new(Some(&i18n("Coming Up")));
        coming.add_css_class("heading");
        coming.set_xalign(0.0);
        coming.add_css_class("calendar-day-panel-heading");
        let lower = gtk::Box::new(gtk::Orientation::Vertical, 0);
        lower.append(&coming);
        lower.append(&agenda.root);
        let split = gtk::Paned::new(gtk::Orientation::Vertical);
        split.set_start_child(Some(&grid.root));
        split.set_end_child(Some(&lower));
        split.set_resize_start_child(true);
        split.set_shrink_start_child(false);
        split.set_shrink_end_child(false);
        split.set_wide_handle(false);
        // Most of it to the hours, the rest to what is coming up.
        split.set_position(520);

        let column = gtk::Box::new(gtk::Orientation::Vertical, 0);
        column.set_width_request(
            crate::calendar::prefs::CalendarPrefs::load()
                .day_panel_width
                .clamp(MIN_WIDTH, MAX_WIDTH),
        );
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
        let (c, st) = (column.clone(), start.clone());
        drag.connect_drag_update(move |g, _, _| {
            let Some(x) = surface_x(g) else {
                return;
            };
            let (width, from) = st.get();
            c.set_width_request((width + (from - x) as i32).clamp(MIN_WIDTH, MAX_WIDTH));
        });
        let c = column.clone();
        drag.connect_drag_end(move |_, _, _| {
            let mut p = crate::calendar::prefs::CalendarPrefs::load();
            p.day_panel_width = c.width_request();
            p.save();
        });
        edge.add_controller(drag);
        // Only while the panel is on screen: hidden, it is refilled when it
        // comes back.
        let weak = root.downgrade();
        let s = sender.input_sender().clone();
        gtk::glib::timeout_add_seconds_local(TICK, move || match weak.upgrade() {
            Some(root) => {
                if root.is_mapped() {
                    let _ = s.send(CalendarInput::PanelTick);
                }
                gtk::glib::ControlFlow::Continue
            }
            None => gtk::glib::ControlFlow::Break,
        });
        column.append(&header);
        column.append(&split);
        root.append(&column);
        DayPanel {
            root,
            header,
            title,
            today,
            grid,
            agenda,
        }
    }

    pub(super) fn set_title(&self, day: NaiveDate) {
        let today = chrono::Local::now().date_naive();
        let text = if day == today {
            i18n("Today")
        } else if day == today + Duration::days(1) {
            i18n("Tomorrow")
        } else if day == today - Duration::days(1) {
            i18n("Yesterday")
        } else {
            long_day(day)
        };
        self.title.set_label(&text);
        self.title.set_tooltip_text(Some(&long_day(day)));
        self.today.set_sensitive(day != today);
    }
}

impl CalendarPage {
    /// Whether the panel's header carries the window's controls: it does
    /// while it is the rightmost pane.
    pub(crate) fn set_panel_controls(&self, on: bool) {
        self.parts.panel.header.set_show_end_title_buttons(on);
    }

    /// A copy of the Calendars list for a sidebar: the list, and its foot.
    pub(crate) fn sidebar_calendars(&self) -> (gtk::Widget, gtk::Widget) {
        self.parts.side.sidebar_panel()
    }

    /// The Calendars button in the header: hidden while a sidebar holds
    /// the list (the account rail). The search bar goes with it, to the
    /// top of the sidebar and always shown there, and comes back under
    /// the header with its button.
    pub(crate) fn set_calendars_in_sidebar(&self, on: bool) {
        self.parts.side.button.set_visible(!on);
        self.parts.search_btn.set_visible(!on);
        let (bar, side) = (&self.parts.search_bar, &self.parts.side_search);
        let in_side = bar.parent().as_ref() == Some(side.upcast_ref());
        // A focused search taken out leaves the window to pick the next
        // focus, which can land on (and select) a sidebar row: the views
        // take it first.
        if (on != in_side) && bar.focus_child().is_some() {
            self.parts.views.grab_focus();
        }
        if on && !in_side {
            self.parts.main.remove(bar);
            bar.add_css_class("sidebar-search");
            side.append(bar);
            bar.set_search_mode(true);
        } else if !on && in_side {
            side.remove(bar);
            bar.remove_css_class("sidebar-search");
            self.parts.main.add_top_bar(bar);
            // Back under the header it shows only while it narrows.
            let empty = self
                .parts
                .search_bar
                .child()
                .and_then(|c| c.first_child())
                .and_downcast::<gtk::SearchEntry>()
                .is_none_or(|e| e.text().is_empty());
            if empty {
                bar.set_search_mode(false);
            }
        }
    }

    /// Ctrl+F from the window: open the search and put the cursor in it.
    pub(crate) fn open_search(&self) {
        self.parts.search_bar.set_search_mode(true);
        if let Some(entry) = self.parts.search_bar.child().and_then(|c| c.first_child()) {
            entry.grab_focus();
        }
    }

    /// The search bar (a showcase opens it).
    pub(crate) fn parts_search(&self) -> gtk::SearchBar {
        self.parts.search_bar.clone()
    }

    /// The sidebar's place for the search, for the app to hand over.
    pub(crate) fn sidebar_search(&self) -> gtk::Widget {
        self.parts.side_search.clone().upcast()
    }

    /// The panel's widget, for the app to place on the window's right.
    pub(crate) fn panel_widget(&self) -> gtk::Widget {
        self.parts.panel.root.clone().upcast()
    }

    /// Fill the panel for its day: the hours, and what is coming up.
    /// Today's list starts now, so it holds only what is still to come;
    /// another day's starts after it while the hours above show it, and
    /// with it while they are hidden.
    pub(super) fn refresh_panel(&mut self) {
        let day = self.panel_day;
        let hours = self.prefs.day_panel_hours;
        let ahead = i64::from(self.prefs.coming_up_days);
        let from = crate::calendar::time::day_start(day);
        let to = crate::calendar::time::day_start(day + Duration::days(1));
        let occs = std::rc::Rc::new(self.occurrences(from, to));
        let now = crate::datefmt::now();
        let today = chrono::Local::now().date_naive();
        let (first, list_from) = if day == today {
            (day, now)
        } else if hours {
            (day + Duration::days(1), to)
        } else {
            (day, from)
        };
        let end = day + Duration::days(1 + ahead);
        let mut list = self.occurrences(list_from, crate::calendar::time::day_start(end));
        list.retain(|o| o.end > list_from);
        // Today's list drops what ends, as it ends.
        self.panel_expires = (day == today)
            .then(|| list.iter().map(|o| o.end).min())
            .flatten();
        let mut both = (*occs).clone();
        both.extend(list.iter().cloned());
        self.panel_shown = std::rc::Rc::new(both);
        self.parts.panel.set_title(day);
        self.parts.panel.grid.root.set_visible(hours);
        self.parts.panel.grid.set(vec![day], occs, self.prefs.default_minutes);
        let nothing = if ahead == 7 {
            i18n("No events in the week ahead.")
        } else {
            let n = ahead as u32;
            ni18n_f(
                "No events in the next {n} day.",
                "No events in the next {n} days.",
                n,
                &[("n", &n.to_string())],
            )
        };
        self.parts.panel.agenda.set(
            &list,
            first,
            (end - first).num_days(),
            (&i18n("Nothing Coming Up"), &nothing),
        );
    }

    /// A minute has passed: refill the panel if an event in its list has
    /// ended since.
    pub(super) fn panel_tick(&mut self) {
        if self.panel_expires.is_some_and(|t| t <= crate::datefmt::now()) {
            self.refresh_panel();
        }
    }

    /// The panel came on screen: read the calendars if nothing has been.
    pub(super) fn panel_shown(&mut self, sender: &ComponentSender<Self>) {
        if self.listed_at.is_none() {
            self.list(sender, false);
        }
        self.refresh_panel();
        self.parts.panel.grid.scroll_to_start(true);
    }

    /// Open the calendar on the panel's day.
    pub(super) fn panel_open(&mut self, sender: &ComponentSender<Self>) {
        self.anchor = self.panel_day;
        self.refresh();
        let _ = sender.output(CalendarOutput::Open);
    }
}
