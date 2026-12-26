//! Settings → Holo Mode: whether there is one, the place its messages stand
//! in, and how finely that is drawn.

use std::cell::Cell;
use std::rc::Rc;

use adw::prelude::*;

use super::super::choices::{index_of, HOLO_QUALITIES, HOLO_RESOLUTIONS};
use super::super::rows::no_truncate;
use super::super::{PrefInput, Preferences, ViewSender};
use crate::config::{HoloQuality, HoloTheme, RELAX_MINUTES};
use crate::i18n::i18n;
use crate::ui::holo::{power_mark, takes_power, theme_picture, traces_rays};
use crate::ui::keymap::{follow, held_is_default, Command, Shortcut};

/// How many themes stand side by side, and the least a picture of one is
/// wide, so that they still fit a phone. It grows with the page.
const ACROSS: u32 = 4;
const PICTURE_MIN_W: i32 = 72;
/// How high one is: 16 to 9 on a page of full width. A flow box gives its
/// children no more height than they insist on, so it is asked for.
const PICTURE_H: i32 = 66;

/// The page, and the rows on it that the window reaches later.
#[derive(Debug)]
pub(in crate::ui::preferences) struct HoloPage {
    pub(in crate::ui::preferences) page: adw::PreferencesPage,
    enabled: adw::SwitchRow,
    theme: adw::PreferencesRow,
    themes: gtk::FlowBox,
    /// On the pictures of the themes that ask much of the graphics card.
    marks: Vec<gtk::Image>,
    background: adw::SwitchRow,
    resolution: adw::ComboRow,
    quality: adw::ComboRow,
    ray_tracing: adw::SwitchRow,
    /// Whether some graphics card here can, once that has been asked.
    can_trace: Rc<Cell<Option<bool>>>,
    relax: adw::SwitchRow,
    relax_after: adw::SpinRow,
}

fn combo<T>(title: &str, choices: &[(&str, T)], on_pick: impl Fn(u32) + 'static) -> adw::ComboRow {
    let names: Vec<String> = choices.iter().map(|(name, _)| i18n(name)).collect();
    let row = adw::ComboRow::new();
    row.set_title(title);
    row.set_model(Some(&gtk::StringList::new(&names.iter().map(String::as_str).collect::<Vec<_>>())));
    no_truncate(&row);
    row.connect_selected_notify(move |row| on_pick(row.selected()));
    row
}

/// One card per theme, in the order of [`HoloTheme::ALL`].
fn gallery(on_pick: Rc<dyn Fn(HoloTheme)>) -> (gtk::FlowBox, Vec<gtk::Image>) {
    let grid = gtk::FlowBox::new();
    grid.add_css_class("icon-gallery");
    grid.add_css_class("holo-gallery");
    grid.set_selection_mode(gtk::SelectionMode::Single);
    grid.set_homogeneous(true);
    grid.set_activate_on_single_click(true);
    grid.set_min_children_per_line(ACROSS);
    grid.set_max_children_per_line(ACROSS);
    grid.set_column_spacing(2);
    grid.set_row_spacing(2);
    grid.set_hexpand(true);
    let mut marks = Vec::new();
    for theme in HoloTheme::ALL {
        let name = i18n(theme.label());
        let picture = gtk::Picture::new();
        picture.set_paintable(theme_picture(theme).as_ref());
        picture.set_content_fit(gtk::ContentFit::Cover);
        picture.set_can_shrink(true);
        picture.set_size_request(PICTURE_MIN_W, PICTURE_H);
        let view = gtk::Overlay::new();
        view.set_child(Some(&picture));
        view.set_overflow(gtk::Overflow::Hidden);
        view.add_css_class("holo-theme");
        if let Some(mark) = power_mark(theme) {
            view.add_overlay(&mark);
            marks.push(mark);
        }
        let label = gtk::Label::new(Some(&name));
        label.set_ellipsize(gtk::pango::EllipsizeMode::End);
        label.add_css_class("icon-gallery-label");
        let cell = gtk::Box::new(gtk::Orientation::Vertical, 6);
        cell.append(&view);
        cell.append(&label);
        let child = gtk::FlowBoxChild::new();
        child.set_child(Some(&cell));
        child.update_property(&[gtk::accessible::Property::Label(&name)]);
        grid.append(&child);
    }
    grid.connect_selected_children_changed(move |grid| {
        let picked = grid.selected_children().first().map(|c| c.index());
        if let Some(theme) = picked.and_then(|i| HoloTheme::ALL.get(usize::try_from(i).ok()?)) {
            on_pick(*theme);
        }
    });
    (grid, marks)
}

impl HoloPage {
    pub(in crate::ui::preferences) fn build(model: &Preferences, sender: &ViewSender) -> Self {
        let page = adw::PreferencesPage::new();
        let group = adw::PreferencesGroup::new();
        group.set_title(&i18n("Holo Mode"));
        // There with the mode off too, or the switch would move from under the
        // pointer.
        follow(&group, |group| {
            let keys = held_is_default(Shortcut::Run(Command::HoloMode));
            group.set_description(keys.then(|| i18n("Ctrl+Shift+M or the main menu turns it on.")).as_deref());
        });
        page.add(&group);

        let enabled = adw::SwitchRow::new();
        enabled.set_title(&i18n("Use Holo Mode"));
        enabled.set_active(model.holo.enabled);
        let s = sender.clone();
        enabled.connect_active_notify(move |row| s.input(PrefInput::ToggleHolo(row.is_active())));
        group.add(&enabled);

        let s = sender.clone();
        let (themes, marks) = gallery(Rc::new(move |theme| s.input(PrefInput::SetHoloTheme(theme))));
        let title = gtk::Label::new(Some(&i18n("Theme")));
        title.set_xalign(0.0);
        title.add_css_class("title");
        let body = gtk::Box::new(gtk::Orientation::Vertical, 10);
        body.set_margin_top(12);
        body.set_margin_bottom(12);
        body.set_margin_start(12);
        body.set_margin_end(12);
        body.append(&title);
        body.append(&themes);
        let theme = adw::PreferencesRow::new();
        theme.set_title(&i18n("Theme"));
        theme.set_activatable(false);
        theme.set_focusable(false);
        theme.set_child(Some(&body));
        group.add(&theme);

        let background = adw::SwitchRow::new();
        background.set_title(&i18n("Show the background"));
        let s = sender.clone();
        background.connect_active_notify(move |row| {
            s.input(PrefInput::ToggleHoloBackground(row.is_active()));
        });
        group.add(&background);

        let relax = adw::SwitchRow::new();
        relax.set_title(&i18n("Relaxation timer"));
        let s = sender.clone();
        relax.connect_active_notify(move |row| s.input(PrefInput::ToggleHoloRelax(row.is_active())));
        let relax_after = adw::SpinRow::with_range(f64::from(RELAX_MINUTES.0), f64::from(RELAX_MINUTES.1), 1.0);
        relax_after.set_title(&i18n("Show only the scene after this many idle minutes"));
        relax_after.set_numeric(true);
        let s = sender.clone();
        relax_after.connect_value_notify(move |row| {
            s.input(PrefInput::SetHoloRelaxAfter(row.value().round() as u32));
        });
        let relaxing = adw::PreferencesGroup::new();
        relaxing.set_title(&i18n("Relaxation"));
        relaxing.add(&relax);
        relaxing.add(&relax_after);
        page.add(&relaxing);

        let s = sender.clone();
        let resolution = combo(&i18n("Resolution"), HOLO_RESOLUTIONS, move |i| s.input(PrefInput::SetHoloResolution(i)));
        let s = sender.clone();
        let quality = combo(&i18n("Quality"), HOLO_QUALITIES, move |i| s.input(PrefInput::SetHoloQuality(i)));
        let ray_tracing = adw::SwitchRow::new();
        ray_tracing.set_title(&i18n("Ray tracing"));
        let s = sender.clone();
        ray_tracing.connect_active_notify(move |row| s.input(PrefInput::ToggleHoloRayTracing(row.is_active())));
        let drawing = adw::PreferencesGroup::new();
        drawing.set_title(&i18n("Background Rendering"));
        drawing.add(&resolution);
        drawing.add(&quality);
        drawing.add(&ray_tracing);
        page.add(&drawing);

        let can_trace = Rc::new(Cell::new(None));
        let page = Self { page, enabled, theme, themes, marks, background, resolution, quality, ray_tracing, can_trace, relax, relax_after };
        page.update_view(model);
        page
    }

    /// The rows as the settings now are: they can change in the mode itself.
    pub(in crate::ui::preferences) fn update_view(&self, model: &Preferences) {
        match HoloTheme::ALL.iter().position(|t| *t == model.holo.theme).and_then(|at| self.themes.child_at_index(at as i32)) {
            Some(child) if !child.is_selected() => self.themes.select_child(&child),
            Some(_) => {}
            // One that is not offered. Any card selected would replace it.
            None => self.themes.unselect_all(),
        }
        let (on, shown) = (model.holo.enabled, model.holo.enabled && model.holo.background);
        self.enabled.set_active(on);
        self.background.set_active(model.holo.background);
        self.background.set_sensitive(on);
        self.theme.set_sensitive(on);
        self.themes.set_sensitive(shown);
        self.resolution.set_selected(index_of(HOLO_RESOLUTIONS, &model.holo.resolution));
        self.resolution.set_sensitive(shown);
        self.quality.set_selected(index_of(HOLO_QUALITIES, &model.holo.quality));
        self.quality.set_sensitive(shown);
        for mark in &self.marks {
            mark.set_visible(takes_power(model.holo.quality));
        }
        let ultra = shown && model.holo.quality == HoloQuality::Ultra;
        self.ray_tracing.set_active(model.holo.ray_tracing);
        self.ray_tracing.set_sensitive(ultra && self.can_trace.get() != Some(false));
        if ultra && self.can_trace.get().is_none() {
            self.ask_the_card();
        }
        self.relax.set_active(model.holo.relax);
        self.relax.set_sensitive(shown);
        self.relax_after.set_value(f64::from(model.holo.relax_minutes()));
        self.relax_after.set_sensitive(shown && model.holo.relax);
    }

    /// Gray the switch where no graphics card can trace rays. That takes the
    /// Vulkan drivers a moment, so it is only asked once Ultra is picked.
    fn ask_the_card(&self) {
        self.can_trace.set(Some(true));
        let (can_trace, row) = (self.can_trace.clone(), self.ray_tracing.downgrade());
        gtk::glib::spawn_future_local(async move {
            if gtk::gio::spawn_blocking(traces_rays).await.unwrap_or(false) {
                return;
            }
            can_trace.set(Some(false));
            if let Some(row) = row.upgrade() {
                row.set_sensitive(false);
                row.set_tooltip_text(Some(&i18n("This computer's graphics card has no ray tracing.")));
            }
        });
    }
}
