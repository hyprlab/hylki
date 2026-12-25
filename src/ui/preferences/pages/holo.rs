//! Settings → Holo Mode: the place its messages stand in.

use std::rc::Rc;

use adw::prelude::*;

use super::super::{PrefInput, Preferences, ViewSender};
use crate::config::HoloTheme;
use crate::i18n::i18n;
use crate::ui::holo::theme_picture;
use crate::ui::keymap::{follow, held_is_default, Command, Shortcut};

/// How many themes stand side by side, and the least a picture of one is
/// wide, so that they still fit a phone. It grows with the page.
const ACROSS: u32 = 4;
const PICTURE_MIN_W: i32 = 72;

/// The page, and the rows on it that the window reaches later.
#[derive(Debug)]
pub(in crate::ui::preferences) struct HoloPage {
    pub(in crate::ui::preferences) page: adw::PreferencesPage,
    themes: gtk::FlowBox,
    background: adw::SwitchRow,
}

/// One card per theme, in the order of [`HoloTheme::ALL`].
fn gallery(on_pick: Rc<dyn Fn(HoloTheme)>) -> gtk::FlowBox {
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
    for theme in HoloTheme::ALL {
        let name = i18n(theme.label());
        let picture = gtk::Picture::new();
        picture.set_paintable(theme_picture(theme).as_ref());
        picture.set_content_fit(gtk::ContentFit::Cover);
        picture.set_can_shrink(true);
        picture.set_size_request(PICTURE_MIN_W, -1);
        picture.set_overflow(gtk::Overflow::Hidden);
        picture.add_css_class("holo-theme");
        let label = gtk::Label::new(Some(&name));
        label.set_ellipsize(gtk::pango::EllipsizeMode::End);
        label.add_css_class("icon-gallery-label");
        let cell = gtk::Box::new(gtk::Orientation::Vertical, 6);
        cell.append(&picture);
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
    grid
}

impl HoloPage {
    pub(in crate::ui::preferences) fn build(model: &Preferences, sender: &ViewSender) -> Self {
        let page = adw::PreferencesPage::new();
        let group = adw::PreferencesGroup::new();
        group.set_title(&i18n("Holo Mode"));
        follow(&group, |group| {
            let keys = held_is_default(Shortcut::Run(Command::HoloMode));
            group.set_description(keys.then(|| i18n("Ctrl+Shift+M or the main menu turns it on.")).as_deref());
        });
        page.add(&group);

        let s = sender.clone();
        let themes = gallery(Rc::new(move |theme| s.input(PrefInput::SetHoloTheme(theme))));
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
        let row = adw::PreferencesRow::new();
        row.set_title(&i18n("Theme"));
        row.set_activatable(false);
        row.set_focusable(false);
        row.set_child(Some(&body));
        group.add(&row);

        let background = adw::SwitchRow::new();
        background.set_title(&i18n("Show the background"));
        let s = sender.clone();
        background.connect_active_notify(move |row| {
            s.input(PrefInput::ToggleHoloBackground(row.is_active()));
        });
        group.add(&background);

        let page = Self { page, themes, background };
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
        self.background.set_active(model.holo.background);
        self.themes.set_sensitive(model.holo.background);
    }
}
