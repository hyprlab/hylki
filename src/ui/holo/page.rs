//! What is on the sheets of the stack: the reader's own picture of the
//! message, set ahead of time, or until there is one a page that says who,
//! when, what about, and how it begins. The strip along a sheet's top is a
//! picture of its own, since it goes as the sheet comes to the front.

use gtk::prelude::*;
use gtk::{gdk, graphene, gsk, pango};

use super::camera::{Rect, PAPER_EDGE};
use super::leaf::{self, Leaf};
use super::lift::Heading;
use crate::ui::message_view::{ground_rgba, initial_circle, theme_grounds_for};

/// What a page says.
#[derive(Clone, Debug)]
pub(crate) struct Page {
    pub(crate) sender: String,
    pub(crate) address: String,
    pub(crate) subject: String,
    pub(crate) date: String,
    /// As short as a row of one line has it.
    pub(crate) short: String,
    /// The date as the message itself gives it.
    pub(crate) sent: String,
    /// How the newest message of its conversation begins, on one line.
    pub(crate) begins: String,
    /// How the message begins, as text.
    pub(crate) text: String,
    pub(crate) account: String,
    pub(crate) color: gdk::RGBA,
    pub(crate) face: Option<gdk::Texture>,
    pub(crate) marks: super::slip::Marks,
    /// What it is a page of.
    pub(crate) leaf: Leaf,
}

impl Default for Page {
    fn default() -> Self {
        Self {
            sender: String::new(),
            address: String::new(),
            subject: String::new(),
            date: String::new(),
            short: String::new(),
            sent: String::new(),
            begins: String::new(),
            text: String::new(),
            account: String::new(),
            color: gdk::RGBA::TRANSPARENT,
            face: None,
            marks: Default::default(),
            leaf: Leaf::Mail,
        }
    }
}

impl Page {
    /// What is said first of it, and what next: of a message who sent it, of
    /// anything else its name.
    pub(super) fn says(&self) -> (&str, &str) {
        match self.leaf {
            Leaf::Mail => (&self.sender, &self.subject),
            _ => (&self.subject, &self.sender),
        }
    }
}

/// The theme's colors for paper and ink.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Inks {
    pub(super) paper: gdk::RGBA,
    pub(super) ink: gdk::RGBA,
    /// What the reader lays its cards on, and the cards themselves.
    ground: gdk::RGBA,
    card: gdk::RGBA,
    dark: bool,
}

impl Inks {
    pub(super) fn dark(&self) -> bool {
        self.dark
    }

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
        let dark = adw::StyleManager::default().is_dark();
        let (card, ground, _) = theme_grounds_for(widget, dark);
        Self { paper, ink, ground: ground_rgba(&ground), card: ground_rgba(&card), dark }
    }
}

/// The most text a page can show, whatever the message holds.
const TEXT_LIMIT: usize = 2600;
/// Where the reader has things, in pixels from the paper's edges, so that a
/// page gives way to its picture with little moving.
const MARGIN: f32 = 27.0;
const CARD: f32 = 17.0;
const CARD_MARGIN: f32 = 16.0;
const FACE: f32 = 26.0;
/// A page narrower than this is on a tile.
const NARROW: f32 = 380.0;
/// How high the strip with a message's name is: its text hangs a little
/// below the paper's edge, where the reader has nothing yet.
const STRIP: f32 = PAPER_EDGE + 6.0;

/// Set `page` on a sheet of `size` (window pixels), at `scale`: with the
/// `mail` as the reader draws it, or while there is none with its text.
pub(super) fn draw(
    widget: &gtk::Widget,
    page: &Page,
    inks: &Inks,
    mail: Option<&gdk::Texture>,
    size: (f32, f32),
    scale: f32,
) -> Drawing {
    let snap = gtk::Snapshot::new();
    snap.scale(scale, scale);
    let (w, h) = size;
    snap.append_color(&inks.paper, &graphene::Rect::new(0.0, 0.0, w, h));
    if !matches!(page.leaf, Leaf::Mail) {
        leaf::draw(widget, &snap, page, inks, size);
        return Drawing::of(snap, size, scale);
    }

    let wide = (w - 2.0 * MARGIN).max(40.0);
    let set = |text: &str, px: f32, weight: pango::Weight, lines: i32, width: f32| {
        set(widget, text, px, weight, lines, width)
    };
    let put = |layout: &pango::Layout, x: f32, y: f32, color: &gdk::RGBA| {
        snap.save();
        snap.translate(&graphene::Point::new(x, y));
        snap.append_layout(layout, color);
        snap.restore();
    };
    let faint = |a: f32| gdk::RGBA::new(inks.ink.red(), inks.ink.green(), inks.ink.blue(), a);
    let round = |rect: &graphene::Rect, r: f32, color: &gdk::RGBA| {
        snap.push_rounded_clip(&gsk::RoundedRect::from_rect(*rect, r));
        snap.append_color(color, rect);
        snap.pop();
    };

    let mut y = PAPER_EDGE + 5.0;
    // A tile says when at its top, across from the account: beside the name
    // there is no room.
    let tile = w < NARROW;
    let mut beside = wide * 0.7;
    if tile && !page.date.is_empty() {
        let date = set(&page.date, 13.0, pango::Weight::Medium, 1, wide * 0.6);
        let (dw, dh) = date.pixel_size();
        put(&date, w - MARGIN - dw as f32, y + (17.0 - dh as f32) / 2.0, &faint(0.80));
        beside = (wide - dw as f32 - 28.0).max(40.0);
    }
    if !page.account.is_empty() {
        let color = crate::color::to_hex(&page.color);
        let text = crate::color::tinted_text(&color, 0.18, &crate::color::to_hex(&inks.paper), 4.5);
        let name = set(&page.account, 11.0, pango::Weight::Bold, 1, beside);
        let (nw, nh) = name.pixel_size();
        let chip = graphene::Rect::new(MARGIN, y, nw as f32 + 18.0, 17.0);
        let mut ground = page.color;
        ground.set_alpha(0.18);
        round(&chip, 8.5, &ground);
        put(&name, MARGIN + 9.0, y + (17.0 - nh as f32) / 2.0, &gdk::RGBA::parse(&text).unwrap_or(inks.ink));
    }
    if tile || !page.account.is_empty() {
        y += 17.0 + 12.0;
    }
    let subject = set(&page.subject, 20.0, pango::Weight::Bold, 2, wide);
    put(&subject, MARGIN, y, &inks.ink);
    y += subject.pixel_size().1 as f32 + 18.0;
    snap.append_color(&inks.ground, &graphene::Rect::new(0.0, y, w, (h - y).max(0.0)));
    if let Some(mail) = mail {
        let high = w * mail.height() as f32 / mail.width().max(1) as f32;
        let at = graphene::Rect::new(0.0, y, w, high);
        snap.append_scaled_texture(mail, gsk::ScalingFilter::Trilinear, &at);
        return Drawing::of(snap, size, scale);
    }
    y += 14.0;

    let text: String = page.text.chars().take(TEXT_LIMIT).collect();
    let across = w - 2.0 * (CARD + CARD_MARGIN + 4.0);
    let body = set(&text, 14.0, pango::Weight::Normal, 200, across.max(40.0));
    body.set_line_spacing(1.2);
    let tall = (72.0 + body.pixel_size().1 as f32 + 20.0).min((h - y - CARD).max(1.0));
    round(&graphene::Rect::new(CARD, y, w - 2.0 * CARD, tall), 12.0, &inks.card);

    let (left, right) = (CARD + CARD_MARGIN, w - CARD - CARD_MARGIN);
    let circle = graphene::Rect::new(left, y + 11.0, FACE, FACE);
    let middle = |layout: &pango::Layout| y + 11.0 + (FACE - layout.pixel_size().1 as f32) / 2.0;
    match &page.face {
        Some(face) => {
            snap.push_rounded_clip(&gsk::RoundedRect::from_rect(circle, FACE / 2.0));
            snap.append_texture(face, &circle);
            snap.pop();
        }
        None => {
            let (initial, hue, light) = initial_circle(&page.sender, &page.address, inks.dark);
            round(&circle, FACE / 2.0, &crate::ui::initials::hsl(f64::from(hue), 0.52, f64::from(light) / 100.0));
            let letter = set(&initial, 12.0, pango::Weight::Bold, 1, FACE);
            let x = left + (FACE - letter.pixel_size().0 as f32) / 2.0;
            put(&letter, x, middle(&letter), &gdk::RGBA::WHITE);
        }
    }
    let mut at = right;
    if !tile {
        let date = set(&page.sent, 12.0, pango::Weight::Normal, 1, across * 0.4);
        at = right - 38.0 - date.pixel_size().0 as f32;
        put(&date, at, middle(&date), &faint(0.6));
    }
    let x = left + FACE + 8.0;
    let sender = set(&page.sender, 14.0, pango::Weight::Bold, 1, (at - x - 16.0).max(20.0));
    put(&sender, x, middle(&sender), &inks.ink);
    let x = x + sender.pixel_size().0 as f32 + 8.0;
    if !tile && page.address != page.sender && at - x > 60.0 {
        let address = set(&page.address, 13.0, pango::Weight::Normal, 1, at - x - 16.0);
        put(&address, x, middle(&address), &faint(0.55));
    }
    snap.push_clip(&graphene::Rect::new(CARD, y, w - 2.0 * CARD, tall));
    put(&body, left + 4.0, y + 70.0, &faint(0.94));
    snap.pop();
    Drawing::of(snap, size, scale)
}

/// `text` laid out in the window's font, `px` high.
pub(super) fn set(
    widget: &gtk::Widget,
    text: &str,
    px: f32,
    weight: pango::Weight,
    lines: i32,
    width: f32,
) -> pango::Layout {
    let layout = widget.create_pango_layout(Some(text));
    let mut font = layout.context().font_description().unwrap_or_default();
    font.set_absolute_size(f64::from(px) * f64::from(pango::SCALE));
    font.set_weight(weight);
    layout.set_font_description(Some(&font));
    layout.set_width((width * pango::SCALE as f32) as i32);
    layout.set_wrap(pango::WrapMode::WordChar);
    layout.set_ellipsize(pango::EllipsizeMode::End);
    layout.set_height(-lines);
    layout
}

/// The strip along the top of `page`'s sheet, which is all that shows of one
/// behind another: it says which message it is.
pub(super) fn strip(
    widget: &gtk::Widget,
    renderer: &gsk::Renderer,
    page: &Page,
    inks: &Inks,
    width: f32,
    scale: f32,
) -> gdk::Texture {
    let snap = gtk::Snapshot::new();
    snap.scale(scale, scale);
    let size = (width, STRIP);
    // Its own ground, or a page that is not blank there would show through.
    snap.append_color(&inks.paper, &graphene::Rect::new(0.0, 0.0, size.0, size.1));
    let left = MARGIN;
    let wide = (width - 2.0 * left).max(40.0);
    let put = |layout: &pango::Layout, x: f32, y: f32, color: &gdk::RGBA| {
        snap.save();
        snap.translate(&graphene::Point::new(x, y));
        snap.append_layout(layout, color);
        snap.restore();
    };
    let faint = |a: f32| gdk::RGBA::new(inks.ink.red(), inks.ink.green(), inks.ink.blue(), a);
    let when = set(widget, &page.date, 10.5, pango::Weight::Normal, 1, wide * 0.35);
    let taken = when.pixel_size().0 as f32;
    put(&when, left + wide - taken, 5.0, &faint(0.62));
    let (first, next) = page.says();
    let who = set(widget, first, 11.5, pango::Weight::Bold, 1, wide * 0.32);
    put(&who, left, 4.0, &inks.ink);
    let at = who.pixel_size().0 as f32 + 10.0;
    let room = (wide - at - taken - 16.0).max(20.0);
    let what = set(widget, next, 11.5, pango::Weight::Normal, 1, room);
    put(&what, left + at, 4.0, &faint(0.78));
    render(renderer, snap, size, scale)
}

/// The top of `page`'s sheet as it shows while that is pulled up out of the
/// stack: what the message is about, who sent it and when, on paper that is
/// blank down to the front sheet. In window pixels, the size it is seen at.
pub(super) fn heading(
    widget: &gtk::Widget,
    renderer: &gsk::Renderer,
    page: &Page,
    inks: &Inks,
    room: &Heading,
    scale: f32,
) -> gdk::Texture {
    let snap = gtk::Snapshot::new();
    snap.scale(scale, scale);
    let size = (room.width, room.height);
    snap.append_color(&inks.paper, &graphene::Rect::new(0.0, 0.0, size.0, size.1));
    let left = 24.0;
    let wide = (room.width - 2.0 * left).max(40.0);
    let put = |layout: &pango::Layout, x: f32, y: f32, alpha: f32| {
        let color = gdk::RGBA::new(inks.ink.red(), inks.ink.green(), inks.ink.blue(), alpha);
        snap.save();
        snap.translate(&graphene::Point::new(x, y));
        snap.append_layout(layout, &color);
        snap.restore();
    };
    let tall = |layout: &pango::Layout| layout.pixel_size().1 as f32;
    let what = set(widget, &page.subject, 15.0, pango::Weight::Bold, 1, wide);
    let who = set(widget, &page.sender, 12.5, pango::Weight::Normal, 1, wide * 0.66);
    let when = set(widget, &page.date, 12.5, pango::Weight::Normal, 1, wide * 0.32);
    let both = tall(&what) + 2.0 + tall(&who);
    if room.shows >= both + 6.0 {
        let y = (room.shows - both) / 2.0;
        put(&what, left, y, 1.0);
        let y = y + tall(&what) + 2.0;
        put(&who, left, y, 0.72);
        put(&when, left + wide - when.pixel_size().0 as f32, y, 0.62);
    } else {
        // Room for one line: what it is about.
        put(&what, left, ((room.shows - tall(&what)) / 2.0 + 1.0).max(2.0), 1.0);
    }
    render(renderer, snap, size, scale)
}

/// A live widget's still on its paper, at `live`, as the window lays one
/// over the other.
pub(super) fn frame(
    still: &gdk::Texture,
    live: &Rect,
    paper: &gdk::RGBA,
    size: (f32, f32),
    scale: f32,
) -> Drawing {
    let snap = gtk::Snapshot::new();
    snap.scale(scale, scale);
    snap.append_color(paper, &graphene::Rect::new(0.0, 0.0, size.0, size.1));
    snap.append_texture(still, &graphene::Rect::new(live.x, live.y, live.w, live.h));
    Drawing::of(snap, size, scale)
}

pub(super) fn render(renderer: &gsk::Renderer, snap: gtk::Snapshot, size: (f32, f32), scale: f32) -> gdk::Texture {
    Drawing::of(snap, size, scale).render(renderer)
}

/// Something laid out and not rendered yet, which can also be done a part at
/// a time.
#[derive(Clone)]
pub(super) struct Drawing {
    pub(super) node: gsk::RenderNode,
    /// How much of it there is, in pixels.
    pub(super) view: graphene::Rect,
}

impl Drawing {
    fn of(snap: gtk::Snapshot, size: (f32, f32), scale: f32) -> Self {
        let node = snap.to_node().expect("the paper itself is always drawn");
        Self { node, view: graphene::Rect::new(0.0, 0.0, (size.0 * scale).round(), (size.1 * scale).round()) }
    }

    pub(super) fn render(&self, renderer: &gsk::Renderer) -> gdk::Texture {
        renderer.render_texture(&self.node, Some(&self.view))
    }
}
