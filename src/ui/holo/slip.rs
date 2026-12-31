//! What is on a slip of the list: who wrote, when, what about and how it
//! begins, as a row of the message list has it.

use std::hash::{Hash, Hasher};

use gtk::prelude::*;
use gtk::{gdk, graphene, gsk, pango};

use super::page::{render, set, Inks, Page};
use super::column::{HIGH, WORDS};
use crate::ui::message_view::initial_circle;

/// What a row of the list says besides, which changes while it is there.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub(crate) struct Marks {
    pub(crate) unread: bool,
    pub(crate) starred: bool,
    pub(crate) files: bool,
    /// How many messages the conversation has.
    pub(crate) count: usize,
    /// Stands for the words on it.
    pub(crate) words: u64,
}

const LEFT: f32 = 24.0;
const RIGHT: f32 = 16.0;
const FACE: f32 = 40.0;
const BESIDE_FACE: f32 = 13.0;
const DOT: f32 = 8.0;
const ICON: f32 = 13.0;
/// What is free round the picture on a card.
const INSET: f32 = 6.0;

/// What the open message's slip wears: the desktop's accent, as the selected
/// row of the message list does.
#[derive(Clone, Copy)]
pub(super) struct Accent {
    ground: gdk::RGBA,
    ink: gdk::RGBA,
}

impl Accent {
    #[allow(deprecated)] // lookup_color: named theme colors have no successor yet
    pub(super) fn of(widget: &gtk::Widget) -> Self {
        let style = widget.style_context();
        let ground = style.lookup_color("accent_bg_color").unwrap_or_else(|| adw::StyleManager::default().accent_color_rgba());
        Self { ground, ink: style.lookup_color("accent_fg_color").unwrap_or(gdk::RGBA::WHITE) }
    }
}

/// What `page`'s slip was drawn from, as a number. One with an accent is that
/// of the open message.
pub(super) fn mark(page: &Page, open: Option<Accent>, (width, high): (f32, f32), inks: &Inks, scale: f32) -> u64 {
    let mut h = std::hash::DefaultHasher::new();
    (&page.sender, &page.subject, &page.short, page.marks, open.is_some(), page.face.is_some()).hash(&mut h);
    page.begins.hash(&mut h);
    [width, high, scale, inks.paper.red(), inks.ink.red(), page.color.red(), page.color.green(), page.color.blue()].map(f32::to_bits).hash(&mut h);
    if let Some(Accent { ground, ink }) = open {
        [ground.red(), ground.green(), ground.blue(), ink.red()].map(f32::to_bits).hash(&mut h);
    }
    h.finish()
}

/// The slip of `page` in window pixels, that of the `open` message or another.
pub(super) fn draw(widget: &gtk::Widget, renderer: &gsk::Renderer, page: &Page, open: Option<Accent>, inks: &Inks, size: (f32, f32), scale: f32) -> gdk::Texture {
    let snap = gtk::Snapshot::new();
    snap.scale(scale, scale);
    let width = size.0;
    // Past its edges, or the last pixels would be half paper.
    let ground = graphene::Rect::new(0.0, 0.0, size.0 + 2.0, size.1 + 2.0);
    snap.append_color(&open.map_or(inks.paper, |o| o.ground), &ground);
    let ink = open.map_or(inks.ink, |o| o.ink);
    // On the accent the small print must be stronger to be read as well.
    let faint = |a: f32| gdk::RGBA::new(ink.red(), ink.green(), ink.blue(), if open.is_some() { a.max(0.85) } else { a });
    let put = |layout: &pango::Layout, x: f32, y: f32, color: &gdk::RGBA| {
        snap.save();
        snap.translate(&graphene::Point::new(x, y));
        snap.append_layout(layout, color);
        snap.restore();
    };
    let disc = |x: f32, y: f32, d: f32, color: &gdk::RGBA| {
        let rect = graphene::Rect::new(x, y, d, d);
        snap.push_rounded_clip(&gsk::RoundedRect::from_rect(rect, d / 2.0));
        snap.append_color(color, &rect);
        snap.pop();
    };
    let high = |layout: &pango::Layout| layout.pixel_size().1 as f32;
    let wide = |layout: &pango::Layout| layout.pixel_size().0 as f32;
    let Marks { unread, starred, files, count, .. } = page.marks;

    if unread {
        disc((LEFT - DOT) / 2.0, (HIGH - DOT) / 2.0, DOT, &if open.is_some() { ink } else { page.color });
    }
    let circle = graphene::Rect::new(LEFT, (HIGH - FACE) / 2.0, FACE, FACE);
    let signed = super::leaf::sign(widget, &snap, page, &circle, inks, &ink);
    match &page.face {
        _ if signed => {}
        Some(face) => {
            snap.push_rounded_clip(&gsk::RoundedRect::from_rect(circle, FACE / 2.0));
            snap.append_scaled_texture(face, gsk::ScalingFilter::Trilinear, &circle);
            snap.pop();
        }
        None => {
            let (initial, hue, light) = initial_circle(&page.sender, &page.address, inks.dark());
            disc(circle.x(), circle.y(), FACE, &crate::ui::initials::hsl(f64::from(hue), 0.52, f64::from(light) / 100.0));
            let letter = set(widget, &initial, 17.0, pango::Weight::Bold, 1, FACE);
            put(&letter, LEFT + (FACE - wide(&letter)) / 2.0, (HIGH - high(&letter)) / 2.0, &gdk::RGBA::WHITE);
        }
    }

    let (left, right) = (LEFT + FACE + BESIDE_FACE, width - RIGHT);
    let room = |to: f32| (to - left).max(30.0);
    let weight = if unread { pango::Weight::Bold } else { pango::Weight::Medium };
    let when = set(widget, &page.short, 11.5, if unread { pango::Weight::Semibold } else { pango::Weight::Normal }, 1, room(right) * 0.5);
    let mut to = right - wide(&when);
    let (first, next) = page.says();
    let who = |to: f32| set(widget, first, 14.0, weight, 1, room(to - 10.0));
    let what = |to: f32| set(widget, next, 13.0, if unread { pango::Weight::Semibold } else { pango::Weight::Normal }, 1, room(to - 10.0));
    // The three lines hang in the middle together.
    let lines = [high(&who(to)), high(&what(right)), 0.0];
    let how = set(widget, &page.begins, 12.0, pango::Weight::Normal, 1, room(right));
    let mut y = (HIGH - lines[0] - lines[1] - high(&how) - 2.0) / 2.0;

    put(&when, to, y + (lines[0] - high(&when)) / 2.0, &faint(if unread { 0.88 } else { 0.62 }));
    let icon = |name: &str, x: f32, y: f32, color: gdk::RGBA| {
        let theme = gtk::IconTheme::for_display(&widget.display());
        let found = theme.lookup_icon(name, &[], ICON as i32, scale.ceil() as i32, widget.direction(), gtk::IconLookupFlags::FORCE_SYMBOLIC);
        snap.save();
        snap.translate(&graphene::Point::new(x, y));
        found.snapshot_symbolic(&snap, f64::from(ICON), f64::from(ICON), &[color]);
        snap.restore();
    };
    if starred {
        to -= ICON + 6.0;
        icon("starred-symbolic", to, y + (lines[0] - ICON) / 2.0, if open.is_some() { ink } else { gdk::RGBA::new(0.96, 0.72, 0.16, 1.0) });
    }
    put(&who(to), left, y, &ink);
    y += lines[0] + 1.0;

    let mut to = right;
    if count > 1 {
        let many = set(widget, &count.to_string(), 11.0, pango::Weight::Bold, 1, 60.0);
        let chip = graphene::Rect::new(to - (wide(&many) + 12.0).max(18.0), y + (lines[1] - 16.0) / 2.0, (wide(&many) + 12.0).max(18.0), 16.0);
        snap.push_rounded_clip(&gsk::RoundedRect::from_rect(chip, 8.0));
        snap.append_color(&if open.is_some() { ink } else { faint(0.13) }, &chip);
        snap.pop();
        put(&many, chip.x() + (chip.width() - wide(&many)) / 2.0, chip.y() + (16.0 - high(&many)) / 2.0, &open.map_or(faint(0.80), |o| o.ground));
        to = chip.x();
    }
    if files {
        to -= ICON + if count > 1 { 6.0 } else { 0.0 };
        icon("mail-attachment-symbolic", to, y + (lines[1] - ICON) / 2.0, faint(0.62));
    }
    put(&what(if to < right { to } else { right + 10.0 }), left, y, &faint(if unread { 1.0 } else { 0.86 }));
    y += lines[1] + 1.0;
    put(&how, left, y, &faint(0.60));
    render(renderer, snap, size, scale)
}

/// The card of `page` in a list of some abreast: what it shows, and under that
/// what it is called and who it is from.
pub(super) fn card(widget: &gtk::Widget, renderer: &gsk::Renderer, page: &Page, open: Option<Accent>, inks: &Inks, size: (f32, f32), scale: f32) -> gdk::Texture {
    let snap = gtk::Snapshot::new();
    snap.scale(scale, scale);
    let (wide, high) = size;
    let ground = graphene::Rect::new(0.0, 0.0, wide + 2.0, high + 2.0);
    snap.append_color(&open.map_or(inks.paper, |o| o.ground), &ground);
    let ink = open.map_or(inks.ink, |o| o.ink);
    let room = graphene::Rect::new(INSET, INSET, wide - 2.0 * INSET, high - WORDS - INSET);
    super::leaf::sign(widget, &snap, page, &room, inks, &ink);
    let put = |text: &str, px: f32, weight: pango::Weight, y: f32, strong: f32| {
        let layout = set(widget, text, px, weight, 1, wide - 2.0 * INSET - 4.0);
        // The end of a file's name says what it is.
        layout.set_ellipsize(pango::EllipsizeMode::Middle);
        snap.save();
        snap.translate(&graphene::Point::new(INSET + 2.0, y));
        snap.append_layout(&layout, &gdk::RGBA::new(ink.red(), ink.green(), ink.blue(), strong));
        snap.restore();
        layout.pixel_size().1 as f32
    };
    let y = high - WORDS + 5.0;
    let line = put(&page.subject, 12.0, pango::Weight::Semibold, y, 1.0);
    put(&page.sender, 11.0, pango::Weight::Normal, y + line, if open.is_some() { 0.88 } else { 0.62 });
    render(renderer, snap, size, scale)
}
