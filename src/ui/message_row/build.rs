//! Building one row's widgets, once, for the factory to bind over and over.

use super::row::RowWidgets;
use super::{SwipeSurface, ACCOUNT_COLUMN_PX, PEOPLE_COLUMN_PX, SENDER_COLUMN_PX, TAGS_COLUMN_PX};
use crate::i18n::i18n;
use crate::ui::column_bin::ColumnBin;
use adw::prelude::*;
use relm4::prelude::*;

/// How long the actions under a row take to slide open or shut.
pub(super) const HOVER_REVEAL_MS: u32 = 120;

/// The row's widget tree. The host is what the view wraps in its item
/// widget; everything else hangs off it.
pub(super) fn build_widgets() -> RowWidgets {
    let host = gtk::Box::new(gtk::Orientation::Vertical, 0);
    host.add_css_class("message-item");

    // Replies slide open and shut instead of the list jumping to a new row
    // count the instant a conversation toggles. (PR #79)
    let revealer = gtk::Revealer::new();
    revealer.set_transition_type(gtk::RevealerTransitionType::SlideDown);
    revealer.set_transition_duration(200);
    revealer.set_reveal_child(true);
    host.append(&revealer);

    // A folded date section's heading, shown in place of the rest (#659).
    let fold = super::fold::FoldHeading::new();
    fold.bx.set_visible(false);
    host.append(&fold.bx);

    // The swipe surface: the fixed action strip underneath, the row's real
    // content on top, slid away from it under a drag (#swipe).
    let surface = SwipeSurface::default();
    revealer.set_child(Some(&surface));

    let swipe_bg = gtk::Box::new(gtk::Orientation::Horizontal, 0);
    swipe_bg.set_overflow(gtk::Overflow::Hidden);
    let swipe_inner = gtk::Box::new(gtk::Orientation::Horizontal, 6);
    swipe_inner.set_valign(gtk::Align::Center);
    swipe_inner.set_hexpand(true);
    swipe_inner.set_margin_start(16);
    swipe_inner.set_margin_end(16);
    let swipe_icon = gtk::Image::new();
    let swipe_label = gtk::Label::new(None);
    swipe_inner.append(&swipe_icon);
    swipe_inner.append(&swipe_label);
    swipe_bg.append(&swipe_inner);
    surface.set_background(&swipe_bg);

    let overlay = gtk::Overlay::new();
    surface.set_foreground(&overlay);

    // The pill: the row's content, and under it the actions a hover
    // reveals. They have a line of their own so they never cover the text,
    // and the content keeps its own box so the circle stays centred on the
    // text while the row grows.
    let content = gtk::Box::new(gtk::Orientation::Vertical, 0);
    content.add_css_class("message-row");
    // Anything wider than the row is clipped here rather than painted
    // across the divider into the reader.
    content.set_overflow(gtk::Overflow::Hidden);
    overlay.set_child(Some(&content));
    let main = gtk::Box::new(gtk::Orientation::Horizontal, 8);
    let main_lock = super::height_lock::HeightLock::new(&main);
    content.append(&main_lock);

    // The circle sits in a revealer so Focus Mode can slide it away (and
    // back). SlideRight: folding, the circle moves off past the left edge.
    let avatar_revealer = gtk::Revealer::new();
    avatar_revealer.set_transition_type(gtk::RevealerTransitionType::SlideRight);
    avatar_revealer.set_transition_duration(crate::ui::FOCUS_ANIM_MS);
    avatar_revealer.add_css_class("focus-fade");
    avatar_revealer.set_reveal_child(true);
    // Before GTK 4.22 a revealer always clips its child to its own width,
    // which cut the sides off the account ring All Inboxes draws outside
    // the circle (#706). It only needs the clip while it slides.
    let clip_while_sliding = |r: &gtk::Revealer| {
        r.set_overflow(if r.reveals_child() && r.is_child_revealed() {
            gtk::Overflow::Visible
        } else {
            gtk::Overflow::Hidden
        });
    };
    clip_while_sliding(&avatar_revealer);
    avatar_revealer.connect_reveal_child_notify(clip_while_sliding);
    avatar_revealer.connect_child_revealed_notify(clip_while_sliding);
    let avatar = adw::Avatar::new(38, None, true);
    avatar.set_valign(gtk::Align::Center);
    avatar_revealer.set_child(Some(&avatar));
    main.append(&avatar_revealer);

    let dot = gtk::Box::new(gtk::Orientation::Horizontal, 0);
    dot.add_css_class("unread-dot");
    main.append(&dot);

    let text = gtk::Box::new(gtk::Orientation::Vertical, 2);
    text.set_hexpand(true);
    main.append(&text);

    let top = gtk::Box::new(gtk::Orientation::Horizontal, 6);
    let name = super::name_fit::NameFit::new();
    // All the room it is given, not just its measured width: that can be out
    // of date once a row goes from one line back to a card, and it cut short
    // names that had space to spare.
    name.set_xalign(0.0);
    name.set_hexpand(true);
    name.set_line_classes(&["message-sender"]);
    top.append(&name);
    let answer = gtk::Box::new(gtk::Orientation::Horizontal, 2);
    let replied = gtk::Image::from_icon_name("mail-reply-sender-symbolic");
    let forwarded = gtk::Image::from_icon_name("mail-forward-symbolic");
    for arrow in [&replied, &forwarded] {
        arrow.add_css_class("dim-icon");
        answer.append(arrow);
    }
    top.append(&answer);
    let clip = gtk::Image::from_icon_name("mail-attachment-symbolic");
    clip.add_css_class("dim-icon");
    top.append(&clip);
    // How important the sender marked it (#563), and a column of its own on
    // one line (#334).
    let importance = gtk::Image::from_icon_name("emblem-important-symbolic");
    importance.set_visible(false);
    top.append(&importance);
    let star = gtk::Image::from_icon_name("starred-symbolic");
    star.add_css_class("star-icon");
    top.append(&star);
    // Sent mail's read receipt (#520), beside the date it was sent.
    let receipt = gtk::Image::from_icon_name("hylki-read-receipt-symbolic");
    receipt.set_visible(false);
    top.append(&receipt);
    let date = gtk::Label::new(None);
    date.set_halign(gtk::Align::End);
    // Ellipsized so it stops being the row's floor: it is the one item on
    // this line with no give (#29).
    date.set_ellipsize(gtk::pango::EllipsizeMode::End);
    date.add_css_class("message-date");
    top.append(&date);
    // The conversation chip (thread heads only): the count and the
    // expand/collapse caret merged into one grey pill.
    let chip = gtk::Button::new();
    chip.set_tooltip_text(Some(i18n("Show conversation").as_str()));
    chip.add_css_class("flat");
    chip.add_css_class("thread-chip");
    chip.set_valign(gtk::Align::Center);
    let chip_box = gtk::Box::new(gtk::Orientation::Horizontal, 2);
    // Centred: with the caret hidden the bare count must not sit against
    // the chip's left edge.
    chip_box.set_halign(gtk::Align::Center);
    let chip_count = gtk::Label::new(None);
    chip_box.append(&chip_count);
    // One caret; the "open" class rotates it via a CSS transition. (PR #79)
    let chip_caret = gtk::Image::from_icon_name("pan-end-symbolic");
    chip_caret.add_css_class("thread-toggle-icon");
    chip_box.append(&chip_caret);
    chip.set_child(Some(&chip_box));
    top.append(&chip);
    text.append(&top);

    // The subject and the tag chips at its end, where a long subject gives
    // way before the sender's name would. Hidden whole by Focus Mode.
    let subject_line = gtk::Box::new(gtk::Orientation::Horizontal, 6);
    let subject = gtk::Label::new(None);
    subject.set_halign(gtk::Align::Start);
    subject.set_hexpand(true);
    subject.set_ellipsize(gtk::pango::EllipsizeMode::End);
    subject.add_css_class("message-subject");
    tip_when_cut(&subject);
    subject_line.append(&subject);
    let tags_box = gtk::Box::new(gtk::Orientation::Horizontal, 4);
    tags_box.set_valign(gtk::Align::Center);
    subject_line.append(&tags_box);
    text.append(&subject_line);

    // The message's own text, at full width.
    let preview_line = gtk::Box::new(gtk::Orientation::Horizontal, 4);
    // An encrypted message (#133) shows a lock where its text would be, in
    // the preview's own dimmed color.
    let lock = gtk::Image::from_icon_name("channel-secure-symbolic");
    lock.set_pixel_size(12);
    lock.set_valign(gtk::Align::Center);
    lock.add_css_class("message-preview");
    preview_line.append(&lock);
    let preview = gtk::Label::new(None);
    // Fill (not Start): the layout width then matches the allocation, so
    // the ellipsis lands right where the text is cut.
    preview.set_halign(gtk::Align::Fill);
    preview.set_hexpand(true);
    preview.set_xalign(0.0);
    preview.set_wrap_mode(gtk::pango::WrapMode::WordChar);
    preview.set_ellipsize(gtk::pango::EllipsizeMode::End);
    preview.add_css_class("message-preview");
    tip_when_cut(&preview);
    preview_line.append(&preview);
    text.append(&preview_line);

    // The pills' own line, under the text, when the setting puts them
    // there (#374).
    let pills_line = gtk::Box::new(gtk::Orientation::Horizontal, 0);
    pills_line.set_visible(false);
    text.append(&pills_line);

    // The single-line layout's row (#334): empty and hidden until a row is
    // laid out that way, when the widgets above move into it.
    let line = gtk::Box::new(gtk::Orientation::Horizontal, 8);
    line.set_hexpand(true);
    line.set_visible(false);
    main.append(&line);
    // The columns a card has no place for, which live on that line, each in
    // a bin that keeps it the same width on every row.
    let column_label = |px: i32| {
        let label = gtk::Label::new(None);
        label.set_xalign(0.0);
        label.set_ellipsize(gtk::pango::EllipsizeMode::End);
        let bin = ColumnBin::new(px);
        bin.set_child(Some(&label));
        bin.set_visible(false);
        line.append(&bin);
        (label, bin)
    };
    let (recipients, recipients_col) = column_label(SENDER_COLUMN_PX);
    let (people, people_col) = column_label(PEOPLE_COLUMN_PX);
    let (account, account_col) = column_label(ACCOUNT_COLUMN_PX);
    let name_col = ColumnBin::new(SENDER_COLUMN_PX);
    let subject_col = ColumnBin::new(0);
    let subject_cell = gtk::Box::new(gtk::Orientation::Horizontal, 4);
    // A reply tree's fold arrow (#820): the messages under one fold and
    // open from it, as a conversation does from its chip.
    let twig = gtk::Button::new();
    twig.add_css_class("flat");
    twig.add_css_class("thread-twig");
    twig.set_valign(gtk::Align::Center);
    twig.set_focus_on_click(false);
    twig.set_visible(false);
    let twig_caret = gtk::Image::from_icon_name("pan-end-symbolic");
    twig_caret.add_css_class("thread-toggle-icon");
    twig.set_child(Some(&twig_caret));
    let date_col = ColumnBin::new(-1);
    let tags_col = ColumnBin::new(TAGS_COLUMN_PX);
    tags_col.set_visible(false);
    // The subject takes whatever room the other columns leave.
    subject_col.set_hexpand(true);
    account.add_css_class("message-account");
    let due = gtk::Label::new(None);
    due.set_width_chars(9);
    due.set_xalign(1.0);
    due.set_ellipsize(gtk::pango::EllipsizeMode::End);
    let due_col = ColumnBin::new(-1);
    due_col.set_child(Some(&due));
    due_col.set_visible(false);
    line.append(&due_col);

    // The last reply's rail: a real dotted border on a widget spanning
    // exactly the row's top half, so it ends at the node dot. Added before
    // the node so the dot draws over where they meet.
    let rail_stub = gtk::Box::new(gtk::Orientation::Vertical, 0);
    rail_stub.set_halign(gtk::Align::Start);
    rail_stub.set_homogeneous(true);
    let stub = gtk::Box::new(gtk::Orientation::Horizontal, 0);
    stub.add_css_class("thread-rail-stub");
    rail_stub.append(&stub);
    rail_stub.append(&gtk::Box::new(gtk::Orientation::Horizontal, 0));
    overlay.add_overlay(&rail_stub);

    // The node dot where a reply meets the conversation's rail.
    let node = gtk::Box::new(gtk::Orientation::Horizontal, 0);
    node.add_css_class("thread-node");
    node.set_halign(gtk::Align::Start);
    node.set_valign(gtk::Align::Center);
    overlay.add_overlay(&node);

    let hover_reveal = gtk::Revealer::new();
    hover_reveal.set_transition_type(gtk::RevealerTransitionType::SlideDown);
    hover_reveal.set_transition_duration(HOVER_REVEAL_MS);
    // Put in its place, there or beside the text, once a row is filled.
    let hover_box = gtk::Grid::new();
    hover_box.add_css_class("row-hover-actions");
    hover_box.set_row_spacing(2);
    hover_box.set_column_spacing(2);
    content.append(&hover_reveal);
    // Holds the strip beside the text, and slides it open there as the
    // other does under it. Out of the row while shut, so the row's spacing
    // keeps no room for it.
    let side_reveal = gtk::Revealer::new();
    side_reveal.set_transition_duration(HOVER_REVEAL_MS);
    let side_bin = super::strip_bin::StripBin::new(&side_reveal);
    side_bin.set_visible(false);

    RowWidgets {
        host,
        revealer,
        fold,
        surface,
        swipe_bg,
        swipe_inner,
        swipe_icon,
        swipe_label,
        overlay,
        hover_reveal,
        side_reveal,
        side_bin,
        hover_box,
        hover_buttons: Default::default(),
        hover_place: Default::default(),
        hover_motion: gtk::EventControllerMotion::new(),
        rail_stub,
        node,
        content,
        main,
        main_lock,
        recipients,
        recipients_col,
        people,
        people_col,
        importance,
        account,
        account_col,
        tags_col,
        due,
        due_col,
        name_col,
        subject_col,
        subject_cell,
        twig,
        twig_caret,
        date_col,
        avatar_revealer,
        avatar,
        dot,
        text,
        top,
        line,
        name,
        answer,
        replied,
        forwarded,
        clip,
        star,
        receipt,
        date,
        chip,
        chip_count,
        chip_caret,
        subject_line,
        pills_line,
        subject,
        tags_box,
        preview_line,
        lock,
        preview,
    }
}

/// The label's whole text as its tooltip, offered only while the row cuts
/// it short: a subject or preview that fits has nothing more to show (#673).
/// It is read from the label when asked, so a recycled row never shows the
/// text of the message it held before.
fn tip_when_cut(label: &gtk::Label) {
    label.set_has_tooltip(true);
    label.connect_query_tooltip(|label, _, _, _, tooltip| {
        if !label.layout().is_ellipsized() {
            return false;
        }
        if label.uses_markup() {
            tooltip.set_markup(Some(&label.label()));
        } else {
            tooltip.set_text(Some(&label.text()));
        }
        true
    });
}
