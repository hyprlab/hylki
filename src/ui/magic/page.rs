//! A message set as a page, for the sheets of the stack: who, when, what
//! about, and how it begins. The one in front is the live reader instead,
//! and a page once read keeps the reader's own picture.

use gtk::prelude::*;
use gtk::{gdk, graphene, gsk, pango};

use super::camera::{under_edge, Rect, PAPER_EDGE};
use crate::ui::initials::InitialsPaintable;

/// What a page says.
#[derive(Clone, Debug)]
pub(crate) struct Page {
    pub(crate) sender: String,
    pub(crate) subject: String,
    pub(crate) date: String,
    /// How the message begins, as text.
    pub(crate) text: String,
    pub(crate) account: String,
    pub(crate) color: gdk::RGBA,
    pub(crate) face: Option<gdk::Texture>,
}

/// The theme's colors for paper and ink.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Inks {
    pub(super) paper: gdk::RGBA,
    pub(super) ink: gdk::RGBA,
}

impl Inks {
    #[allow(deprecated)] // lookup_color: named theme colors have no successor yet
    pub(super) fn of(widget: &gtk::Widget) -> Self {
        let style = widget.style_context();
        let find = |name: &str, or: gdk::RGBA| style.lookup_color(name).unwrap_or(or);
        let mut paper = find("window_bg_color", gdk::RGBA::WHITE);
        paper.set_alpha(1.0);
        let mut ink = find("window_fg_color", gdk::RGBA::BLACK);
        // Over the paper, since the theme's text color is see-through.
        let a = ink.alpha();
        let over = |i: f32, p: f32| i * a + p * (1.0 - a);
        ink = gdk::RGBA::new(
            over(ink.red(), paper.red()),
            over(ink.green(), paper.green()),
            over(ink.blue(), paper.blue()),
            1.0,
        );
        Self { paper, ink }
    }
}

/// The most text a page can show, whatever the message holds.
const TEXT_LIMIT: usize = 2600;
/// The page's side margin, about the reader's own.
const MARGIN: f32 = 24.0;
const FACE: f32 = 36.0;

/// Set `page` on a sheet of `size` (window pixels), at `scale`.
pub(super) fn draw(
    widget: &gtk::Widget,
    renderer: &gsk::Renderer,
    page: &Page,
    inks: &Inks,
    size: (f32, f32),
    scale: f32,
) -> gdk::Texture {
    let snap = gtk::Snapshot::new();
    snap.scale(scale, scale);
    let (w, h) = size;
    snap.append_color(&inks.paper, &graphene::Rect::new(0.0, 0.0, w, h));

    let left = MARGIN;
    let wide = (w - 2.0 * left).max(40.0);
    let base = {
        let set = widget.pango_context().font_description();
        let size = set.map_or(0, |d| d.size());
        if size > 0 { size as f32 / pango::SCALE as f32 } else { 11.0 }
    };
    let set = |text: &str, times: f32, weight: pango::Weight, lines: i32, width: f32| {
        let layout = widget.create_pango_layout(Some(text));
        let mut font = layout.context().font_description().unwrap_or_default();
        font.set_size((base * times * pango::SCALE as f32) as i32);
        font.set_weight(weight);
        layout.set_font_description(Some(&font));
        layout.set_width((width * pango::SCALE as f32) as i32);
        layout.set_wrap(pango::WrapMode::WordChar);
        layout.set_ellipsize(pango::EllipsizeMode::End);
        layout.set_height(-lines);
        layout
    };
    let put = |layout: &pango::Layout, x: f32, y: f32, color: &gdk::RGBA| {
        snap.save();
        snap.translate(&graphene::Point::new(x, y));
        snap.append_layout(layout, color);
        snap.restore();
    };
    let faint = |a: f32| gdk::RGBA::new(inks.ink.red(), inks.ink.green(), inks.ink.blue(), a);
    // What shows of a sheet behind another is its top: it says which message
    // it is.
    let when = set(&page.date, 0.72, pango::Weight::Normal, 1, wide * 0.35);
    let taken = when.pixel_size().0 as f32;
    put(&when, left + wide - taken, 3.0, &faint(0.62));
    let who = set(&page.sender, 0.78, pango::Weight::Bold, 1, wide * 0.32);
    put(&who, left, 2.0, &inks.ink);
    let at = who.pixel_size().0 as f32 + 10.0;
    let what = set(&page.subject, 0.78, pango::Weight::Normal, 1, (wide - at - taken - 16.0).max(20.0));
    put(&what, left + at, 2.0, &faint(0.78));

    let mut y = PAPER_EDGE + 14.0;

    if !page.account.is_empty() {
        let name = set(&page.account, 0.82, pango::Weight::Bold, 1, wide);
        let (nw, nh) = name.pixel_size();
        let chip = graphene::Rect::new(left, y, nw as f32 + 20.0, nh as f32 + 6.0);
        let round = gsk::RoundedRect::from_rect(chip, chip.height() / 2.0);
        snap.push_rounded_clip(&round);
        snap.append_color(&page.color, &chip);
        snap.pop();
        let on = gdk::RGBA::parse(crate::color::readable_text(&crate::color::to_hex(&page.color)))
            .unwrap_or(gdk::RGBA::WHITE);
        put(&name, left + 10.0, y + 3.0, &on);
        y += chip.height() + 12.0;
    }

    let subject = set(&page.subject, 1.5, pango::Weight::Ultrabold, 2, wide);
    put(&subject, left, y, &inks.ink);
    y += subject.pixel_size().1 as f32 + 16.0;

    let circle = graphene::Rect::new(left, y, FACE, FACE);
    snap.push_rounded_clip(&gsk::RoundedRect::from_rect(circle, FACE / 2.0));
    match (&page.face, InitialsPaintable::for_name(&page.sender)) {
        (Some(face), _) => snap.append_texture(face, &circle),
        (None, Some(initials)) => {
            snap.save();
            snap.translate(&graphene::Point::new(left, y));
            initials.snapshot(&snap, f64::from(FACE), f64::from(FACE));
            snap.restore();
        }
        (None, None) => snap.append_color(&faint(0.15), &circle),
    }
    snap.pop();
    let date = set(&page.date, 0.9, pango::Weight::Normal, 1, wide * 0.4);
    let (dw, dh) = date.pixel_size();
    put(&date, left + wide - dw as f32, y + (FACE - dh as f32) / 2.0, &faint(0.6));
    let names = (wide - FACE - 12.0 - dw as f32 - 16.0).max(20.0);
    let sender = set(&page.sender, 1.0, pango::Weight::Bold, 1, names);
    let sh = sender.pixel_size().1 as f32;
    put(&sender, left + FACE + 12.0, y + (FACE - sh) / 2.0, &inks.ink);
    y += FACE + 14.0;
    snap.append_color(&faint(0.12), &graphene::Rect::new(left, y, wide, 1.0));
    y += 18.0;

    let text: String = page.text.chars().take(TEXT_LIMIT).collect();
    let body = set(&text, 1.05, pango::Weight::Normal, 200, wide);
    body.set_line_spacing(1.25);
    let foot = h - PAPER_EDGE - 8.0;
    if foot > y {
        snap.push_clip(&graphene::Rect::new(0.0, y, w, foot - y));
        put(&body, left, y, &faint(0.88));
        snap.pop();
    }
    render(renderer, snap, size, scale)
}

/// The live reader's still on its paper, as the window lays one over the
/// other.
pub(super) fn frame(
    renderer: &gsk::Renderer,
    still: &gdk::Texture,
    paper: &gdk::RGBA,
    size: (f32, f32),
    scale: f32,
) -> gdk::Texture {
    let snap = gtk::Snapshot::new();
    snap.scale(scale, scale);
    let whole = Rect::new(0.0, 0.0, size.0, size.1);
    let live = under_edge(&whole);
    snap.append_color(paper, &graphene::Rect::new(0.0, 0.0, size.0, size.1));
    snap.append_texture(still, &graphene::Rect::new(live.x, live.y, live.w, live.h));
    render(renderer, snap, size, scale)
}

fn render(renderer: &gsk::Renderer, snap: gtk::Snapshot, size: (f32, f32), scale: f32) -> gdk::Texture {
    let node = snap.to_node().expect("the paper itself is always drawn");
    let view = graphene::Rect::new(0.0, 0.0, (size.0 * scale).round(), (size.1 * scale).round());
    renderer.render_texture(&node, Some(&view))
}
