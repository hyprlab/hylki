//! The Mail Merge dialog (#447): where the rows come from, a preview of each
//! message as it will go, and Send for all of them.
//!
//! An `adw::MessageDialog`, as Create Event is (see `ui::dialog`).

use std::cell::RefCell;
use std::path::Path;
use std::rc::Rc;

use adw::prelude::*;

use crate::config::ComposeFormat;
use crate::contacts::Contact;
use crate::i18n::{i18n, i18n_f, ni18n_f};
use crate::mail::merge::{group_table, parse_csv, Letter, Missing, Place, Table};

/// What the dialog opens with.
pub(crate) struct Start {
    /// The message as written, fields and all.
    pub(crate) letter: Letter,
    pub(crate) format: ComposeFormat,
    /// The contact groups that can be sent to instead of a file, by name.
    pub(crate) groups: Vec<(String, Vec<Contact>)>,
}

/// The messages the rows make, and what stands in the way of sending them.
#[derive(Default)]
struct Merged {
    letters: Vec<Letter>,
    /// Rows left out for want of an address.
    skipped: usize,
    /// Why nothing can be sent yet.
    problem: Option<String>,
    /// The fields the message names that the rows lack. Nothing is sent
    /// until they are taken out of the message or left empty.
    missing: Vec<Missing>,
}

/// Rows to merge with, or why there are none, and what they are called:
/// the file's name or the group's.
type Source = (Result<Option<Table>, String>, String);

/// The table's messages. A To with nothing in it goes to the column of
/// addresses; one with no field would send every message to the same place.
/// With `blank`, a field the table lacks is left empty.
fn merge(start: &Start, table: &Table, blank: bool) -> Merged {
    let mut letter = start.letter.clone();
    let needs_field = || Merged {
        problem: Some(i18n(
            "To needs the field that holds the address, such as {{Email}}.",
        )),
        ..Default::default()
    };
    if letter.to.trim().is_empty() {
        match table.address_column() {
            Some(col) => letter.to = format!("{{{{{}}}}}", table.columns[col]),
            None => return needs_field(),
        }
    } else if !letter.to_has_field() {
        return needs_field();
    }
    let missing = table.missing_fields(&letter);
    if !missing.is_empty() && !blank {
        return Merged {
            missing,
            ..Default::default()
        };
    }
    let mut merged = Merged {
        missing,
        ..Default::default()
    };
    for row in 0..table.rows.len() {
        let one = table.letter_for(&letter, row, start.format, blank);
        if one.sendable() {
            merged.letters.push(one);
        } else {
            merged.skipped += 1;
        }
    }
    if merged.letters.is_empty() {
        merged.problem = Some(i18n("No row has an address to send to."));
    }
    merged
}

/// Where a missing field is written, as its row says it.
fn places_label(places: &[Place]) -> String {
    let names: Vec<String> = places
        .iter()
        .map(|p| match p {
            Place::To => i18n("To"),
            Place::Cc => i18n("Cc"),
            Place::Bcc => i18n("Bcc"),
            Place::ReplyTo => i18n("Reply-To"),
            Place::Subject => i18n("Subject"),
            Place::Text => i18n("Text"),
        })
        .collect();
    i18n_f("In {places}", &[("places", &names.join(", "))])
}

/// A label for one line of the preview's header.
fn header_line(grid: &gtk::Grid, row: i32, title: &str) -> gtk::Label {
    let name = gtk::Label::new(Some(title));
    name.set_xalign(1.0);
    name.set_yalign(0.0);
    name.add_css_class("dim-label");
    let value = gtk::Label::new(None);
    value.set_xalign(0.0);
    value.set_wrap(true);
    value.set_wrap_mode(gtk::pango::WrapMode::WordChar);
    value.set_hexpand(true);
    value.set_selectable(true);
    grid.attach(&name, 0, row, 1, 1);
    grid.attach(&value, 1, row, 1, 1);
    value
}

/// How long `n` messages take, one every `interval`, as the rate row says
/// it.
fn duration_label(n: usize, interval: std::time::Duration) -> String {
    let secs = interval.as_secs_f64() * n.saturating_sub(1) as f64;
    let minutes = (secs / 60.0).ceil() as u32;
    if secs < 60.0 {
        i18n("Takes under a minute")
    } else if minutes <= 1 {
        i18n("Takes about a minute")
    } else if minutes < 120 {
        ni18n_f(
            "Takes about {n} minute",
            "Takes about {n} minutes",
            minutes,
            &[("n", &minutes.to_string())],
        )
    } else {
        let hours = (f64::from(minutes) / 60.0).round() as u32;
        ni18n_f(
            "Takes about {n} hour",
            "Takes about {n} hours",
            hours,
            &[("n", &hours.to_string())],
        )
    }
}

/// Kept free between the dialog and the edges of the window it is over.
const EDGE: i32 = 12;

/// Keeps the dialog, buttons and all, inside the window it is over: what is
/// above the buttons scrolls once there is no more room.
///
/// It opens centred, but one that grows while open keeps its top edge, and a
/// Wayland client cannot move it. A small dialog that a file filled ran off
/// the bottom of the screen with its Send button, though no taller than the
/// window.
///
/// The references are weak: rows inside the scroller hold on to this, and
/// strong ones would keep the closed dialog and its composer in memory.
#[allow(deprecated)] // adw::MessageDialog, see ui::dialog
#[derive(Clone)]
struct Fit {
    dialog: gtk::glib::WeakRef<adw::MessageDialog>,
    scroller: gtk::glib::WeakRef<gtk::ScrolledWindow>,
    parent: gtk::glib::WeakRef<gtk::Window>,
}

#[allow(deprecated)] // adw::MessageDialog, see ui::dialog
impl Fit {
    /// How tall a widget wants to be at the width it wants, where its text
    /// wraps.
    fn natural(widget: &impl IsA<gtk::Widget>) -> i32 {
        let width = widget.measure(gtk::Orientation::Horizontal, -1).1;
        widget.measure(gtk::Orientation::Vertical, width).1
    }

    /// Show it centred, as tall as it needs, up to the window's height.
    fn open(&self) {
        let (Some(dialog), Some(scroller)) = (self.dialog.upgrade(), self.scroller.upgrade())
        else {
            return;
        };
        let window = self.parent.upgrade().map_or(0, |w| w.height());
        if window <= 0 {
            dialog.present();
            return;
        }
        let hold_to = |height: i32| {
            let buttons = Self::natural(&dialog) - Self::natural(&scroller);
            scroller.set_max_content_height((height - buttons).max(1));
        };
        hold_to(window - 2 * EDGE);
        let opened = Self::natural(&dialog);
        dialog.present();
        // From here on there is only the room below its top edge.
        hold_to(room_below(window, opened) - EDGE);
    }

    /// Open it again, centred, if what it now shows no longer fits below
    /// its top edge.
    fn reopen_if_cut(&self) {
        let (Some(dialog), Some(scroller)) = (self.dialog.upgrade(), self.scroller.upgrade())
        else {
            return;
        };
        let cut = scroller
            .child()
            .is_some_and(|c| Self::natural(&c) > scroller.max_content_height());
        if cut && dialog.is_visible() {
            dialog.set_visible(false);
            self.open();
        }
    }
}

/// From the top edge of a dialog `dialog` tall, centred over a window
/// `window` tall, to the window's bottom edge.
fn room_below(window: i32, dialog: i32) -> i32 {
    window - (window - dialog).max(0) / 2
}

/// Show the dialog over `parent`. `done` gets the messages to send, one per
/// row with an address, and the wait from one to the next if the rate is
/// limited.
#[allow(deprecated)] // adw::MessageDialog, see ui::dialog
pub(crate) fn show(
    parent: &gtk::Window,
    start: Start,
    done: impl Fn(Vec<Letter>, Option<std::time::Duration>) + 'static,
) {
    let dialog = crate::ui::dialog::message_dialog(Some(parent), Some(&i18n("Mail Merge")), None);
    dialog.add_response("cancel", &i18n("Cancel"));
    dialog.add_response("send", &i18n("Send"));
    dialog.set_response_appearance("send", adw::ResponseAppearance::Suggested);
    dialog.set_response_enabled("send", false);
    dialog.set_close_response("cancel");

    let form = gtk::ListBox::new();
    form.add_css_class("boxed-list");
    form.set_selection_mode(gtk::SelectionMode::None);

    // Contact groups are offered only where there are some.
    let source = (!start.groups.is_empty()).then(|| {
        let row = adw::ComboRow::new();
        row.set_title(&i18n("Send to"));
        let mut labels = vec![i18n("A CSV file")];
        labels.extend(start.groups.iter().map(|(name, _)| name.clone()));
        let labels: Vec<&str> = labels.iter().map(String::as_str).collect();
        row.set_model(Some(&gtk::StringList::new(&labels)));
        form.append(&row);
        row
    });

    let file_row = adw::ActionRow::new();
    file_row.set_title(&i18n("CSV file"));
    file_row.set_subtitle(&i18n("Its first row names the fields."));
    let choose = gtk::Button::with_label(&i18n("Choose…"));
    choose.set_valign(gtk::Align::Center);
    file_row.add_suffix(&choose);
    file_row.set_activatable_widget(Some(&choose));
    form.append(&file_row);

    let fields_row = adw::ActionRow::new();
    fields_row.set_title(&i18n("Fields"));
    fields_row.set_subtitle_selectable(true);
    fields_row.set_visible(false);
    form.append(&fields_row);

    let note = gtk::Label::new(None);
    note.set_xalign(0.0);
    note.set_wrap(true);
    note.set_visible(false);

    // Fields the message names that the rows lack, each with where it is
    // written, and the way past them short of editing the message.
    let missing_title = gtk::Label::new(None);
    missing_title.set_xalign(0.0);
    missing_title.set_wrap(true);
    missing_title.add_css_class("heading");
    let missing_list = gtk::ListBox::new();
    missing_list.add_css_class("boxed-list");
    missing_list.set_selection_mode(gtk::SelectionMode::None);
    let blank_row = adw::SwitchRow::new();
    blank_row.set_title(&i18n("Leave these fields empty"));
    missing_list.append(&blank_row);
    let missing_box = gtk::Box::new(gtk::Orientation::Vertical, 6);
    missing_box.append(&missing_title);
    missing_box.append(&missing_list);
    missing_box.set_visible(false);

    // The preview: one message at a time, stepped through with the arrows.
    let back = gtk::Button::from_icon_name("go-previous-symbolic");
    back.add_css_class("flat");
    back.set_tooltip_text(Some(&i18n("Previous")));
    let next = gtk::Button::from_icon_name("go-next-symbolic");
    next.add_css_class("flat");
    next.set_tooltip_text(Some(&i18n("Next")));
    let count = gtk::Label::new(None);
    count.add_css_class("numeric");
    let title = gtk::Label::new(Some(&i18n("Preview")));
    title.add_css_class("heading");
    title.set_xalign(0.0);
    title.set_hexpand(true);
    let stepper = gtk::Box::new(gtk::Orientation::Horizontal, 4);
    stepper.append(&title);
    stepper.append(&back);
    stepper.append(&count);
    stepper.append(&next);

    let grid = gtk::Grid::new();
    grid.set_column_spacing(12);
    grid.set_row_spacing(4);
    let to = header_line(&grid, 0, &i18n("To"));
    let subject = header_line(&grid, 1, &i18n("Subject"));
    let body = gtk::Label::new(None);
    body.set_xalign(0.0);
    body.set_yalign(0.0);
    body.set_wrap(true);
    body.set_wrap_mode(gtk::pango::WrapMode::WordChar);
    body.set_selectable(true);
    let scroller = gtk::ScrolledWindow::new();
    scroller.set_hscrollbar_policy(gtk::PolicyType::Never);
    scroller.set_min_content_height(80);
    scroller.set_propagate_natural_height(true);
    scroller.set_max_content_height(240);
    scroller.set_child(Some(&body));
    let card = gtk::Box::new(gtk::Orientation::Vertical, 8);
    card.add_css_class("card");
    for side in [
        gtk::Widget::set_margin_top,
        gtk::Widget::set_margin_bottom,
        gtk::Widget::set_margin_start,
        gtk::Widget::set_margin_end,
    ] {
        side(grid.upcast_ref(), 10);
        side(scroller.upcast_ref(), 10);
    }
    card.append(&grid);
    card.append(&gtk::Separator::new(gtk::Orientation::Horizontal));
    card.append(&scroller);
    let preview = gtk::Box::new(gtk::Orientation::Vertical, 6);
    preview.append(&stepper);
    preview.append(&card);
    preview.set_visible(false);

    // How fast the messages go, for a provider that limits it.
    let rate = crate::config::load_merge_rate();
    let rate_row = adw::ExpanderRow::new();
    rate_row.set_title(&i18n("Limit sending rate"));
    rate_row.set_show_enable_switch(true);
    rate_row.set_enable_expansion(rate.on);
    rate_row.set_expanded(rate.on);
    let count_row = adw::ActionRow::new();
    count_row.set_title(&i18n("Messages"));
    let count_spin = gtk::SpinButton::with_range(1.0, 1000.0, 1.0);
    count_spin.set_value(f64::from(rate.count.clamp(1, 1000)));
    count_spin.set_valign(gtk::Align::Center);
    count_spin.set_numeric(true);
    let per_minute = i18n("per minute");
    let per_hour = i18n("per hour");
    let per = gtk::DropDown::from_strings(&[per_minute.as_str(), per_hour.as_str()]);
    per.set_selected(u32::from(rate.per_hour));
    per.set_valign(gtk::Align::Center);
    count_row.add_suffix(&count_spin);
    count_row.add_suffix(&per);
    count_row.set_activatable_widget(Some(&count_spin));
    rate_row.add_row(&count_row);
    let rate_list = gtk::ListBox::new();
    rate_list.add_css_class("boxed-list");
    rate_list.set_selection_mode(gtk::SelectionMode::None);
    rate_list.append(&rate_row);
    rate_list.set_visible(false);
    let rate_now = {
        let (rate_row, count_spin, per) = (rate_row.clone(), count_spin.clone(), per.clone());
        move || crate::config::MergeRate {
            on: rate_row.enables_expansion(),
            count: count_spin.value_as_int().max(1) as u32,
            per_hour: per.selected() == 1,
        }
    };

    let bx = gtk::Box::new(gtk::Orientation::Vertical, 12);
    bx.set_size_request(460, -1);
    bx.append(&form);
    bx.append(&missing_box);
    bx.append(&note);
    bx.append(&preview);
    bx.append(&rate_list);
    // The dialog is held to its window (see `Fit`): what does not fit
    // above the buttons scrolls.
    // A scrolled window clips at its edges, which would cut the lists'
    // outlines, shadows and focus rings: the content keeps a margin for
    // them, which the stylesheet takes back outside, so the lists still
    // line up with the buttons. The undershoots shade a cut edge.
    for side in [
        gtk::Widget::set_margin_top,
        gtk::Widget::set_margin_bottom,
        gtk::Widget::set_margin_start,
        gtk::Widget::set_margin_end,
    ] {
        side(bx.upcast_ref(), 8);
    }
    let outer = gtk::ScrolledWindow::new();
    outer.add_css_class("merge-dialog-scroll");
    outer.add_css_class("undershoot-top");
    outer.add_css_class("undershoot-bottom");
    outer.set_hscrollbar_policy(gtk::PolicyType::Never);
    outer.set_propagate_natural_height(true);
    outer.set_propagate_natural_width(true);
    outer.set_child(Some(&bx));
    dialog.set_extra_child(Some(&outer));
    let fit = Fit {
        dialog: dialog.downgrade(),
        scroller: outer.downgrade(),
        parent: parent.downgrade(),
    };

    let start = Rc::new(start);
    let merged = Rc::new(RefCell::new(Merged::default()));
    let shown = Rc::new(std::cell::Cell::new(0usize));

    // The message on show.
    let show_one = {
        let (merged, shown, start) = (merged.clone(), shown.clone(), start.clone());
        let (back, next, count) = (back.clone(), next.clone(), count.clone());
        move || {
            let merged = merged.borrow();
            let n = merged.letters.len();
            let i = shown.get().min(n.saturating_sub(1));
            let Some(letter) = merged.letters.get(i) else {
                return;
            };
            to.set_label(&letter.to);
            subject.set_label(&letter.subject);
            body.set_label(letter.preview_text(start.format).trim());
            count.set_label(&i18n_f(
                "{n} of {total}",
                &[("n", &(i + 1).to_string()), ("total", &n.to_string())],
            ));
            back.set_sensitive(i > 0);
            next.set_sensitive(i + 1 < n);
        }
    };
    let show_one = Rc::new(show_one);

    // The rate's subtitle: how long this many messages take at it.
    let show_rate = {
        let (merged, rate_row, rate_now) = (merged.clone(), rate_row.clone(), rate_now.clone());
        Rc::new(move || {
            let n = merged.borrow().letters.len();
            match rate_now().interval() {
                Some(interval) if n > 1 => {
                    rate_row.set_subtitle(&duration_label(n, interval));
                }
                _ => rate_row.set_subtitle(""),
            }
        })
    };
    {
        let show_rate = show_rate.clone();
        rate_row.connect_enable_expansion_notify(move |_| show_rate());
    }
    {
        let show_rate = show_rate.clone();
        count_spin.connect_value_changed(move |_| show_rate());
    }
    {
        let show_rate = show_rate.clone();
        per.connect_selected_notify(move |_| show_rate());
    }

    // The rows in use: their fields, their messages, the count to send,
    // made again when the source changes or the switch is turned.
    let current: Rc<RefCell<Source>> = Rc::new(RefCell::new((Ok(None), String::new())));
    let refresh = {
        let (merged, shown, start) = (merged.clone(), shown.clone(), start.clone());
        let (dialog, fields_row, note, preview) = (
            dialog.clone(),
            fields_row.clone(),
            note.clone(),
            preview.clone(),
        );
        let (missing_box, missing_title, missing_list, blank_row) = (
            missing_box.clone(),
            missing_title.clone(),
            missing_list.clone(),
            blank_row.clone(),
        );
        let (show_one, current) = (show_one.clone(), current.clone());
        let (rate_list, show_rate) = (rate_list.clone(), show_rate.clone());
        move || {
            let (table, name) = &*current.borrow();
            let blank = blank_row.is_active();
            let result = match table {
                Ok(Some(t)) => merge(&start, t, blank),
                Ok(None) => Merged::default(),
                Err(e) => Merged {
                    problem: Some(e.clone()),
                    ..Default::default()
                },
            };
            // The switch stays put, being what may have called this.
            while let Some(row) = missing_list
                .row_at_index(0)
                .filter(|r| r.upcast_ref::<gtk::Widget>() != blank_row.upcast_ref::<gtk::Widget>())
            {
                missing_list.remove(&row);
            }
            for (i, m) in result.missing.iter().enumerate() {
                let row = adw::ActionRow::new();
                row.set_use_markup(false);
                row.set_title(&format!("{{{{{}}}}}", m.name));
                row.set_subtitle(&places_label(&m.places));
                let icon = gtk::Image::from_icon_name("dialog-warning-symbolic");
                icon.add_css_class("warning");
                row.add_prefix(&icon);
                missing_list.insert(&row, i as i32);
            }
            missing_title.set_label(&i18n_f("Not in {source}", &[("source", name)]));
            missing_box.set_visible(!result.missing.is_empty());
            match table {
                Ok(Some(t)) => {
                    let names: Vec<String> =
                        t.columns.iter().map(|c| format!("{{{{{c}}}}}")).collect();
                    fields_row.set_subtitle(&names.join("  "));
                    fields_row.set_visible(true);
                }
                _ => fields_row.set_visible(false),
            }
            note.remove_css_class("error");
            note.remove_css_class("dim-label");
            if let Some(problem) = &result.problem {
                note.set_label(problem);
                note.add_css_class("error");
            } else if result.skipped > 0 {
                let n = result.skipped as u32;
                note.set_label(&ni18n_f(
                    "{n} row has no address and is left out.",
                    "{n} rows have no address and are left out.",
                    n,
                    &[("n", &n.to_string())],
                ));
                note.add_css_class("dim-label");
            }
            note.set_visible(result.problem.is_some() || result.skipped > 0);
            let n = result.letters.len() as u32;
            let ready = result.problem.is_none() && (result.missing.is_empty() || blank) && n > 0;
            dialog.set_response_enabled("send", ready);
            dialog.set_response_label(
                "send",
                &if ready {
                    ni18n_f(
                        "Send {n} Message",
                        "Send {n} Messages",
                        n,
                        &[("n", &n.to_string())],
                    )
                } else {
                    i18n("Send")
                },
            );
            preview.set_visible(ready);
            rate_list.set_visible(ready);
            *merged.borrow_mut() = result;
            show_rate();
            shown.set(0);
            show_one();
        }
    };
    let refresh = Rc::new(refresh);
    let use_table = {
        let (current, refresh) = (current.clone(), refresh.clone());
        Rc::new(move |source: Source| {
            *current.borrow_mut() = source;
            refresh();
        })
    };
    {
        let refresh = refresh.clone();
        let fit = fit.clone();
        blank_row.connect_active_notify(move |_| {
            refresh();
            fit.reopen_if_cut();
        });
    }
    // The file last read, kept for going back to it from a group.
    let file_table: Rc<RefCell<Source>> = Rc::new(RefCell::new((Ok(None), String::new())));

    {
        let (shown, show_one) = (shown.clone(), show_one.clone());
        back.connect_clicked(move |_| {
            shown.set(shown.get().saturating_sub(1));
            show_one();
        });
    }
    {
        let (shown, show_one) = (shown.clone(), show_one.clone());
        next.connect_clicked(move |_| {
            shown.set(shown.get() + 1);
            show_one();
        });
    }

    {
        let (use_table, file_table, file_row) =
            (use_table.clone(), file_table.clone(), file_row.clone());
        let (dialog_ref, fit) = (dialog.clone(), fit.clone());
        choose.connect_clicked(move |_| {
            let picker = csv_file_dialog();
            let fit = fit.clone();
            let (use_table, file_table, file_row) =
                (use_table.clone(), file_table.clone(), file_row.clone());
            picker.open(Some(&dialog_ref), gtk::gio::Cancellable::NONE, move |res| {
                let Some(path) = res.ok().and_then(|f| f.path()) else {
                    return;
                };
                let name = file_name(&path);
                file_row.set_subtitle(&name);
                let source = (read_table(&path), name);
                *file_table.borrow_mut() = source.clone();
                use_table(source);
                fit.reopen_if_cut();
            });
        });
    }

    if let Some(row) = &source {
        let (use_table, file_table, file_row, start) = (
            use_table.clone(),
            file_table.clone(),
            file_row.clone(),
            start.clone(),
        );
        let fit = fit.clone();
        row.connect_selected_notify(move |row| {
            let picked = row.selected() as usize;
            file_row.set_visible(picked == 0);
            match picked.checked_sub(1).and_then(|i| start.groups.get(i)) {
                Some((name, members)) => use_table((Ok(Some(group_table(members))), name.clone())),
                None => use_table(file_table.borrow().clone()),
            }
            fit.reopen_if_cut();
        });
    }

    dialog.connect_response(None, move |_, resp| {
        let rate = rate_now();
        crate::config::save_merge_rate(rate);
        if resp == "send" {
            done(
                std::mem::take(&mut merged.borrow_mut().letters),
                rate.interval(),
            );
        }
    });
    // The file last chosen, here or in the field palette, to start from.
    if let Some(path) = crate::config::load_merge_file() {
        let name = file_name(&path);
        file_row.set_subtitle(&name);
        let source = (read_table(&path), name);
        *file_table.borrow_mut() = source.clone();
        use_table(source);
    }
    fit.open();
    showcase(&dialog, &file_row, &blank_row, &|source| {
        use_table(source);
        fit.reopen_if_cut();
    });
}

/// HYLKI_SHOWCASE_MERGE=<csv>:<png> (demo only) reads the file as if it
/// were chosen and captures the dialog two seconds later; with
/// HYLKI_SHOWCASE_MERGE_BLANK missing fields are left empty first, and
/// with HYLKI_SHOWCASE_MERGE_SEND it then sends.
#[allow(deprecated)] // adw::MessageDialog, see ui::dialog
fn showcase(
    dialog: &adw::MessageDialog,
    file_row: &adw::ActionRow,
    blank_row: &adw::SwitchRow,
    use_table: &dyn Fn(Source),
) {
    let (Ok(v), Some(_)) = (
        std::env::var("HYLKI_SHOWCASE_MERGE"),
        std::env::var_os("HYLKI_DEMO"),
    ) else {
        return;
    };
    let Some((csv, png)) = v.split_once(':') else {
        return;
    };
    file_row.set_subtitle(csv);
    use_table((read_table(Path::new(csv)), file_name(Path::new(csv))));
    if std::env::var_os("HYLKI_SHOWCASE_MERGE_BLANK").is_some() {
        blank_row.set_active(true);
    }
    let (dialog, png) = (dialog.clone(), png.to_string());
    gtk::glib::timeout_add_seconds_local_once(2, move || {
        crate::ui::showcase::showcase_capture(dialog.upcast_ref(), &png);
        if std::env::var_os("HYLKI_SHOWCASE_MERGE_SEND").is_some() {
            dialog.response("send");
        }
    });
}

/// The file chooser for a merge's CSV file.
pub(crate) fn csv_file_dialog() -> gtk::FileDialog {
    let picker = gtk::FileDialog::builder()
        .title(i18n("Choose a CSV File"))
        .build();
    let filter = gtk::FileFilter::new();
    filter.set_name(Some(&i18n("CSV files")));
    for pattern in ["*.csv", "*.CSV", "*.tsv", "*.txt"] {
        filter.add_pattern(pattern);
    }
    filter.add_mime_type("text/csv");
    let filters = gtk::gio::ListStore::new::<gtk::FileFilter>();
    filters.append(&filter);
    let any = gtk::FileFilter::new();
    any.set_name(Some(&i18n("All files")));
    any.add_pattern("*");
    filters.append(&any);
    picker.set_filters(Some(&filters));
    picker
}

/// A file's name, as the dialog shows it.
fn file_name(path: &Path) -> String {
    path.file_name()
        .map(|n| n.to_string_lossy().to_string())
        .unwrap_or_default()
}

/// A CSV file's table, or why it could not be read.
fn read_table(path: &Path) -> Result<Option<Table>, String> {
    let bytes = std::fs::read(path).map_err(|e| {
        i18n_f(
            "The file could not be read: {error}",
            &[("error", &e.to_string())],
        )
    })?;
    parse_csv(&bytes).map(Some)
}

#[cfg(test)]
mod tests {
    use super::{duration_label, room_below};
    use crate::config::MergeRate;
    use std::time::Duration;

    /// The measures of a 1280x800 KDE screen, where Send was out of sight.
    #[test]
    fn a_dialog_that_grows_has_the_room_below_its_top() {
        assert_eq!(room_below(754, 226), 754 - 264);
        assert_eq!(room_below(754, 754), 754);
        // Taller than its window, it starts at the top.
        assert_eq!(room_below(400, 500), 400);
    }

    #[test]
    fn a_rate_is_a_wait_between_messages() {
        let rate = |on, count, per_hour| MergeRate {
            on,
            count,
            per_hour,
        };
        assert_eq!(rate(false, 30, false).interval(), None);
        assert_eq!(rate(true, 0, false).interval(), None);
        assert_eq!(
            rate(true, 30, false).interval(),
            Some(Duration::from_secs(2))
        );
        assert_eq!(
            rate(true, 100, true).interval(),
            Some(Duration::from_secs_f64(36.0))
        );
    }

    /// The first message goes at once: 200 messages are 199 waits.
    #[test]
    fn the_rate_row_says_how_long_the_merge_takes() {
        assert_eq!(
            duration_label(12, Duration::from_secs(1)),
            "Takes under a minute"
        );
        assert_eq!(
            duration_label(31, Duration::from_secs(2)),
            "Takes about a minute"
        );
        assert_eq!(
            duration_label(200, Duration::from_secs(2)),
            "Takes about 7 minutes"
        );
        assert_eq!(
            duration_label(200, Duration::from_secs(36)),
            "Takes about 2 hours"
        );
    }
}
