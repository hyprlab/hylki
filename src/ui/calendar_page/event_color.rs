//! The event editor's Color row (#756): the event's own color (RFC 7986
//! `COLOR`), or none, which draws it in its calendar's. A Google calendar
//! offers Google's colors, the only ones it keeps. Greyed out on a calendar
//! whose server drops the color, which would lose it unseen.

use std::cell::RefCell;
use std::rc::Rc;

use adw::prelude::*;

use crate::calendar::store::CalInfo;
use crate::calendar::{google_colors, PALETTE};
use crate::i18n::{i18n, i18n_f};
use crate::ui::context_menu::{custom_swatch_widget, swatch_widget};

/// The colors a calendar keeps for an event.
#[derive(Clone, PartialEq)]
pub(super) enum Colors {
    Any,
    /// Google's own, through its API.
    Google,
    /// None, and whose server drops them.
    Dropped(String),
}

impl Colors {
    pub(super) fn of(cal: &CalInfo) -> Colors {
        match &cal.drops_event_color {
            None => Colors::Any,
            Some(_) if cal.on_google() && google_colors::ready(&cal.uid) => Colors::Google,
            Some(p) => Colors::Dropped(p.clone()),
        }
    }
}

/// What one disc in the picker stands for.
#[derive(Clone, PartialEq)]
enum Disc {
    Calendar,
    Palette(&'static str),
    Google(&'static str),
    Custom,
}

#[derive(Clone)]
pub(super) struct ColorRow {
    pub(super) row: adw::ActionRow,
    chosen: Rc<RefCell<Option<String>>>,
    calendar: Rc<RefCell<String>>,
    /// What the calendar picked keeps.
    colors: Rc<RefCell<Colors>>,
    dot: gtk::DrawingArea,
    discs: Rc<Vec<(Disc, gtk::ToggleButton)>>,
}

impl ColorRow {
    /// `color` is the event's own, `calendar` its calendar's, `colors`
    /// what that calendar keeps.
    pub(super) fn new(color: Option<&str>, calendar: &str, colors: Colors) -> ColorRow {
        // Kept as written, even a color GTK can't read, so an edit of
        // something else doesn't drop it.
        let chosen = Rc::new(RefCell::new(color.map(str::to_string)));
        let cal_color = Rc::new(RefCell::new(calendar.to_string()));
        let colors = Rc::new(RefCell::new(colors));
        let row = adw::ActionRow::new();
        row.set_title(&i18n("Color"));

        let dot = gtk::DrawingArea::new();
        dot.set_content_width(16);
        dot.set_content_height(16);
        {
            let (chosen, cal_color, colors) = (chosen.clone(), cal_color.clone(), colors.clone());
            dot.set_draw_func(move |_, cr, w, h| {
                let c = Self::kept(&chosen.borrow(), &colors.borrow())
                    .filter(|_| !matches!(*colors.borrow(), Colors::Dropped(_)))
                    .filter(|c| gtk::gdk::RGBA::parse(c).is_ok())
                    .unwrap_or_else(|| cal_color.borrow().clone());
                super::paint::dot(cr, f64::from(w) / 2.0, f64::from(h) / 2.0, 7.0, super::paint::Rgba::hex(&c));
            });
        }
        let button = gtk::MenuButton::new();
        button.set_child(Some(&dot));
        button.add_css_class("flat");
        button.set_valign(gtk::Align::Center);
        button.set_tooltip_text(Some(&i18n("Color")));
        row.add_suffix(&button);
        row.set_activatable_widget(Some(&button));

        let pop = gtk::Popover::new();
        let flow = gtk::FlowBox::new();
        flow.set_selection_mode(gtk::SelectionMode::None);
        flow.set_homogeneous(true);
        flow.set_min_children_per_line(6);
        flow.set_max_children_per_line(6);
        flow.set_column_spacing(4);
        flow.set_row_spacing(4);
        let mut discs = vec![(Disc::Calendar, Self::calendar_disc(&cal_color))];
        for c in PALETTE {
            discs.push((Disc::Palette(c), Self::disc(swatch_widget(c, true).upcast(), c)));
        }
        for c in google_colors::PALETTE {
            discs.push((Disc::Google(c), Self::disc(swatch_widget(c, true).upcast(), c)));
        }
        let custom = Self::own_color(&chosen.borrow());
        discs.push((
            Disc::Custom,
            Self::disc(custom_swatch_widget(custom.as_deref()).upcast(), &i18n("Custom color…")),
        ));
        for (_, b) in &discs {
            flow.insert(b, -1);
        }
        pop.set_child(Some(&flow));
        button.set_popover(Some(&pop));

        let me = ColorRow {
            row,
            chosen,
            calendar: cal_color,
            colors,
            dot,
            discs: Rc::new(discs),
        };
        for (disc, b) in me.discs.iter() {
            let (me2, disc, pop) = (me.clone(), disc.clone(), pop.clone());
            b.connect_clicked(move |b| {
                pop.popdown();
                match &disc {
                    Disc::Calendar => me2.pick(None),
                    Disc::Palette(c) | Disc::Google(c) => me2.pick(Some(c.to_string())),
                    Disc::Custom => {
                        // The disc stays as it was until a color comes back.
                        me2.mark();
                        me2.choose_custom(b);
                    }
                }
            });
        }
        me.mark();
        me
    }

    /// What becomes of the color `chosen` in a calendar that keeps `colors`:
    /// Google's closest one there.
    fn kept(chosen: &Option<String>, colors: &Colors) -> Option<String> {
        match (chosen, colors) {
            (Some(c), Colors::Google) => google_colors::nearest(c).map(str::to_string),
            (c, _) => c.clone(),
        }
    }

    /// A color the palette doesn't have.
    fn own_color(chosen: &Option<String>) -> Option<String> {
        chosen.clone().filter(|c| {
            gtk::gdk::RGBA::parse(c).is_ok() && !PALETTE.iter().any(|p| p.eq_ignore_ascii_case(c))
        })
    }

    fn disc(child: gtk::Widget, tip: &str) -> gtk::ToggleButton {
        let b = gtk::ToggleButton::new();
        b.add_css_class("flat");
        b.add_css_class("circular");
        b.set_child(Some(&child));
        b.set_tooltip_text(Some(tip));
        b
    }

    /// The calendar's own color, which follows the Calendar row.
    fn calendar_disc(color: &Rc<RefCell<String>>) -> gtk::ToggleButton {
        let area = gtk::DrawingArea::new();
        area.set_content_width(16);
        area.set_content_height(16);
        area.set_valign(gtk::Align::Center);
        let c = color.clone();
        area.set_draw_func(move |_, cr, w, h| {
            super::paint::dot(cr, f64::from(w) / 2.0, f64::from(h) / 2.0, 6.0, super::paint::Rgba::hex(&c.borrow()));
        });
        Self::disc(area.upcast(), &i18n("Calendar color"))
    }

    fn pick(&self, color: Option<String>) {
        *self.chosen.borrow_mut() = color;
        self.mark();
    }

    /// Press the disc of the color chosen, and say it on the row.
    fn mark(&self) {
        let colors = self.colors.borrow().clone();
        let chosen = self.color();
        let custom = Self::own_color(&chosen);
        for (disc, b) in self.discs.iter() {
            let offered = match disc {
                Disc::Calendar => true,
                Disc::Google(_) => colors == Colors::Google,
                Disc::Palette(_) | Disc::Custom => colors != Colors::Google,
            };
            if let Some(cell) = b.parent() {
                cell.set_visible(offered);
            }
            b.set_active(match disc {
                Disc::Calendar => chosen.is_none(),
                Disc::Palette(c) | Disc::Google(c) => chosen.as_deref().is_some_and(|x| x.eq_ignore_ascii_case(c)),
                Disc::Custom => custom.is_some(),
            });
        }
        self.row.set_sensitive(!matches!(colors, Colors::Dropped(_)));
        self.row.set_subtitle(&match colors {
            Colors::Dropped(p) => i18n_f("Not supported by {provider}", &[("provider", &p)]),
            _ if chosen.is_none() => i18n("Calendar color"),
            _ => String::new(),
        });
        self.dot.queue_draw();
    }

    fn choose_custom(&self, disc: &gtk::ToggleButton) {
        let picker = gtk::ColorDialog::new();
        picker.set_with_alpha(false);
        picker.set_title(&i18n("Color"));
        let now = self.chosen.borrow().clone().unwrap_or_else(|| self.calendar.borrow().clone());
        let initial = gtk::gdk::RGBA::parse(now.as_str()).unwrap_or(gtk::gdk::RGBA::new(0.5, 0.5, 0.5, 1.0));
        let parent = self.row.root().and_downcast::<gtk::Window>();
        let (me, disc) = (self.clone(), disc.clone());
        picker.choose_rgba(
            parent.as_ref(),
            Some(&initial),
            None::<&gtk::gio::Cancellable>,
            move |res| {
                if let Ok(rgba) = res {
                    let hex = crate::color::to_hex(&rgba);
                    if Self::own_color(&Some(hex.clone())).is_some() {
                        disc.set_child(Some(&custom_swatch_widget(Some(&hex))));
                    }
                    me.pick(Some(hex));
                }
            },
        );
    }

    /// The Calendar row changed: the default color is the new calendar's,
    /// the discs are the colors it keeps, and the row is greyed out when it
    /// keeps none.
    pub(super) fn set_calendar(&self, color: &str, colors: Colors) {
        *self.calendar.borrow_mut() = color.to_string();
        *self.colors.borrow_mut() = colors;
        self.mark();
        if let Some((_, b)) = self.discs.first() {
            if let Some(c) = b.child() {
                c.queue_draw();
            }
        }
    }

    /// The event's own color, or `None` for its calendar's.
    pub(super) fn color(&self) -> Option<String> {
        Self::kept(&self.chosen.borrow(), &self.colors.borrow())
    }
}
