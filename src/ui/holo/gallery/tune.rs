//! Under the themes: how finely they are drawn, as in Settings, so that it
//! can be tried out with the scene in view.

use std::cell::Cell;
use std::rc::Rc;

use gtk::prelude::*;
use gtk::{gio, glib, pango};

use crate::config::{HoloQuality, HoloResolution, HoloSettings};
use crate::i18n::i18n;
use crate::ui::holo::live;
use crate::ui::preferences::choices::{at, index_of, HOLO_QUALITIES, HOLO_RESOLUTIONS};

/// One of them was changed to this.
#[derive(Clone, Copy, Debug)]
pub(crate) enum Tuned {
    Resolution(HoloResolution),
    Quality(HoloQuality),
    RayTracing(bool),
}

impl Tuned {
    pub(crate) fn of(self, now: HoloSettings) -> HoloSettings {
        match self {
            Tuned::Resolution(resolution) => HoloSettings { resolution, ..now },
            Tuned::Quality(quality) => HoloSettings { quality, ..now },
            Tuned::RayTracing(ray_tracing) => HoloSettings { ray_tracing, ..now },
        }
    }
}

/// Tell `then` whether some graphics card here can trace rays. That takes the
/// Vulkan drivers a moment, so it is only asked where Ultra is picked.
pub(crate) fn ask_for_rays(then: impl FnOnce(bool) + 'static) {
    glib::spawn_future_local(async move {
        then(gio::spawn_blocking(live::traces_rays).await.unwrap_or(false));
    });
}

/// What `widget` says where none can.
pub(crate) fn say_no_rays(widget: &impl IsA<gtk::Widget>) {
    widget.set_sensitive(false);
    widget.set_tooltip_text(Some(&i18n("This computer's graphics card has no ray tracing.")));
}

pub(super) struct Tune {
    pub(super) all: gtk::Box,
    resolution: gtk::DropDown,
    quality: gtk::DropDown,
    rays: gtk::ToggleButton,
    /// What they show: only what differs from it was changed here.
    shows: Rc<Cell<HoloSettings>>,
    can_trace: Rc<Cell<Option<bool>>>,
}

/// What a setting is called, small, over what it is set to.
fn words(name: &str) -> (gtk::Box, gtk::Label) {
    let (called, is) = (gtk::Label::new(Some(name)), gtk::Label::new(None));
    called.add_css_class("holo-tune-name");
    for label in [&called, &is] {
        label.set_xalign(0.0);
        label.set_ellipsize(pango::EllipsizeMode::End);
    }
    let both = gtk::Box::new(gtk::Orientation::Vertical, 1);
    both.set_hexpand(true);
    both.append(&called);
    both.append(&is);
    (both, is)
}

fn text_of(item: &gtk::ListItem) -> String {
    item.item().and_downcast::<gtk::StringObject>().map(|s| s.string().into()).unwrap_or_default()
}

/// All of the tile opens the list, its name included.
fn drop_down<T>(name: &str, choices: &[(&str, T)]) -> gtk::DropDown {
    let names: Vec<String> = choices.iter().map(|(name, _)| i18n(name)).collect();
    let row = gtk::DropDown::from_strings(&names.iter().map(String::as_str).collect::<Vec<_>>());
    let shown = gtk::SignalListItemFactory::new();
    let called = name.to_owned();
    shown.connect_bind(move |_, item| {
        let Some(item) = item.downcast_ref::<gtk::ListItem>() else { return };
        let (both, is) = words(&called);
        is.set_text(&text_of(item));
        item.set_child(Some(&both));
    });
    let listed = gtk::SignalListItemFactory::new();
    listed.connect_bind(|_, item| {
        let Some(item) = item.downcast_ref::<gtk::ListItem>() else { return };
        let label = gtk::Label::new(Some(&text_of(item)));
        label.set_xalign(0.0);
        label.set_hexpand(true);
        let check = gtk::Image::from_icon_name("object-select-symbolic");
        item.bind_property("selected", &check, "opacity").transform_to(|_, on: bool| Some(f64::from(u8::from(on)))).sync_create().build();
        let line = gtk::Box::new(gtk::Orientation::Horizontal, 12);
        line.append(&label);
        line.append(&check);
        item.set_child(Some(&line));
    });
    row.set_factory(Some(&shown));
    row.set_list_factory(Some(&listed));
    row.add_css_class("holo-tune");
    row.update_property(&[gtk::accessible::Property::Label(name)]);
    row
}

impl Tune {
    pub(super) fn new() -> Self {
        let all = gtk::Box::new(gtk::Orientation::Horizontal, 0);
        all.set_layout_manager(Some(super::Rows::of(3)));
        let resolution = drop_down(&i18n("Resolution"), HOLO_RESOLUTIONS);
        let quality = drop_down(&i18n("Quality"), HOLO_QUALITIES);
        let (both, says) = words(&i18n("Ray tracing"));
        let switch = gtk::Switch::new();
        switch.set_valign(gtk::Align::Center);
        // The tile is what is clicked.
        switch.set_can_target(false);
        switch.set_can_focus(false);
        let line = gtk::Box::new(gtk::Orientation::Horizontal, 8);
        line.append(&both);
        line.append(&switch);
        let rays = gtk::ToggleButton::new();
        rays.set_child(Some(&line));
        rays.add_css_class("holo-tune");
        rays.set_focus_on_click(false);
        rays.update_property(&[gtk::accessible::Property::Label(&i18n("Ray tracing"))]);
        rays.bind_property("active", &switch, "active").sync_create().build();
        let say = move |rays: &gtk::ToggleButton| says.set_text(&if rays.is_active() { i18n("On") } else { i18n("Off") });
        say(&rays);
        rays.connect_active_notify(say);
        all.append(&resolution);
        all.append(&quality);
        all.append(&rays);
        Self { all, resolution, quality, rays, shows: Rc::default(), can_trace: Rc::default() }
    }

    pub(super) fn connect(&self, tuned: impl Fn(Tuned) + 'static) {
        let tuned = Rc::new(tuned);
        let (shows, tell) = (self.shows.clone(), tuned.clone());
        self.resolution.connect_selected_notify(move |row| {
            let resolution = at(HOLO_RESOLUTIONS, row.selected());
            if resolution != shows.get().resolution {
                tell(Tuned::Resolution(resolution));
            }
        });
        let (shows, tell) = (self.shows.clone(), tuned.clone());
        self.quality.connect_selected_notify(move |row| {
            let quality = at(HOLO_QUALITIES, row.selected());
            if quality != shows.get().quality {
                tell(Tuned::Quality(quality));
            }
        });
        self.rays.connect_clicked(move |rays| tuned(Tuned::RayTracing(rays.is_active())));
    }

    pub(super) fn show(&self, settings: &HoloSettings) {
        self.shows.set(*settings);
        self.resolution.set_selected(index_of(HOLO_RESOLUTIONS, &settings.resolution));
        self.quality.set_selected(index_of(HOLO_QUALITIES, &settings.quality));
        let ultra = settings.quality == HoloQuality::Ultra;
        let traces = ultra && self.can_trace.get() != Some(false);
        self.rays.set_sensitive(traces);
        // Off where it does nothing. What was chosen is kept for Ultra.
        self.rays.set_active(traces && settings.ray_tracing);
        if ultra && self.can_trace.get().is_none() {
            self.can_trace.set(Some(true));
            let (can_trace, rays) = (self.can_trace.clone(), self.rays.downgrade());
            ask_for_rays(move |can| {
                can_trace.set(Some(can));
                if let Some(rays) = rays.upgrade().filter(|_| !can) {
                    say_no_rays(&rays);
                    rays.set_active(false);
                }
            });
        }
    }
}
