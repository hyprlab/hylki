//! Settings → Holo Mode: the place its messages stand in.

use std::rc::Rc;

use adw::prelude::*;
use gtk::gdk;

use super::super::{PrefInput, Preferences, ViewSender};
use crate::config::HoloTheme;
use crate::i18n::i18n;
use crate::ui::keymap::{follow, held_is_default, Command, Shortcut};

/// The least a theme's picture is wide: three still fit a phone. It grows
/// with the page.
const PICTURE_MIN_W: i32 = 72;

/// The page, and the rows on it that the window reaches later.
#[derive(Debug)]
pub(in crate::ui::preferences) struct HoloPage {
    pub(in crate::ui::preferences) page: adw::PreferencesPage,
    themes: gtk::FlowBox,
    background: adw::SwitchRow,
}

fn picture_of(theme: HoloTheme) -> &'static [u8] {
    match theme {
        HoloTheme::Space => include_bytes!("../../../../data/holo/space-small.jpg"),
        HoloTheme::Bliss => include_bytes!("../../../../data/holo/bliss-small.jpg"),
        HoloTheme::Vacation => include_bytes!("../../../../data/holo/vacation-small.jpg"),
    }
}

/// One card per theme, in the order of [`HoloTheme::ALL`].
fn gallery(on_pick: Rc<dyn Fn(HoloTheme)>) -> gtk::FlowBox {
    let grid = gtk::FlowBox::new();
    grid.add_css_class("icon-gallery");
    grid.add_css_class("holo-gallery");
    grid.set_selection_mode(gtk::SelectionMode::Single);
    grid.set_homogeneous(true);
    grid.set_activate_on_single_click(true);
    let across = HoloTheme::ALL.len() as u32;
    grid.set_min_children_per_line(across);
    grid.set_max_children_per_line(across);
    grid.set_column_spacing(2);
    grid.set_row_spacing(2);
    grid.set_hexpand(true);
    for theme in HoloTheme::ALL {
        let name = i18n(theme.label());
        let picture = gtk::Picture::new();
        let bytes = gtk::glib::Bytes::from_static(picture_of(theme));
        if let Ok(texture) = gdk::Texture::from_bytes(&bytes) {
            picture.set_paintable(Some(&texture));
        }
        picture.set_content_fit(gtk::ContentFit::Cover);
        picture.set_can_shrink(true);
        picture.set_size_request(PICTURE_MIN_W, -1);
        picture.set_overflow(gtk::Overflow::Hidden);
        picture.add_css_class("holo-theme");
        let label = gtk::Label::new(Some(&name));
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
            group.set_description(Some(&if held_is_default(Shortcut::Run(Command::HoloMode)) {
                i18n("The open message becomes a sheet of paper in three dimensions, with the rest of the list behind it. Ctrl+Shift+M or the main menu turns it on.")
            } else {
                i18n("The open message becomes a sheet of paper in three dimensions, with the rest of the list behind it.")
            }));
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
        background.set_subtitle(&i18n("Off, it is dark and still behind the messages."));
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
        let at = HoloTheme::ALL.iter().position(|t| *t == model.holo.theme).unwrap_or(0);
        if let Some(child) = self.themes.child_at_index(at as i32).filter(|c| !c.is_selected()) {
            self.themes.select_child(&child);
        }
        self.background.set_active(model.holo.background);
        self.themes.set_sensitive(model.holo.background);
    }
}
