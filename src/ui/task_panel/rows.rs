//! The task panel's rows: what each one shows, worked out first so that a
//! list read again with nothing new in it is left as it is on screen, with
//! its focus and its scroll.

use adw::prelude::*;
use chrono::NaiveDate;

use super::TaskInput;
use crate::calendar::tasks::{Arranged, Section, Task, TaskKey};
use crate::i18n::{i18n, i18n_f};
use crate::ui::calendar_page::{long_day, weekday_name};

/// What a row needs from the panel beyond the task itself.
pub(super) struct Look {
    /// The list's name and color, where several show together.
    pub(super) list: Option<(String, String)>,
    /// Whether the task takes changes now.
    pub(super) enabled: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub(super) enum RowSpec {
    Heading(Section),
    Task(TaskRow),
    /// "Completed", with how many, and whether they are listed under it.
    Done(usize, bool),
}

#[derive(Debug, Clone, PartialEq)]
pub(super) struct TaskRow {
    key: TaskKey,
    title: String,
    note: String,
    /// When it is due, where the heading doesn't say.
    when: String,
    whole_date: String,
    late: bool,
    list: Option<(String, String)>,
    depth: usize,
    done: bool,
    repeats: bool,
    enabled: bool,
}

impl RowSpec {
    pub(super) fn key(&self) -> Option<&TaskKey> {
        match self {
            RowSpec::Task(t) => Some(&t.key),
            _ => None,
        }
    }
}

pub(super) fn specs(a: &Arranged, today: NaiveDate, show_done: bool, most_done: usize, look: impl Fn(&Task) -> Look) -> Vec<RowSpec> {
    let mut out = Vec::new();
    let row = |t: &Task, depth: usize, section: Option<Section>| {
        let Look { list, enabled } = look(t);
        let time = t.due_at.map(crate::datefmt::time);
        let day = match section {
            Some(Section::Today | Section::Tomorrow | Section::Undated) | None => None,
            Some(_) => t.due.map(|d| day_text(d, today)),
        };
        RowSpec::Task(TaskRow {
            key: t.key.clone(),
            title: Some(t.comp.summary.trim().to_string())
                .filter(|s| !s.is_empty())
                .unwrap_or_else(|| i18n("Untitled")),
            note: t
                .comp
                .description
                .lines()
                .map(str::trim)
                .find(|l| !l.is_empty())
                .unwrap_or_default()
                .to_string(),
            when: [day, time.filter(|_| section.is_some())]
                .into_iter()
                .flatten()
                .collect::<Vec<_>>()
                .join(", "),
            whole_date: t.due.map(long_day).unwrap_or_default(),
            late: section == Some(Section::Overdue),
            list,
            depth,
            done: t.done,
            repeats: t.repeats() && !t.done,
            enabled,
        })
    };
    for (section, tasks) in &a.open {
        out.push(RowSpec::Heading(*section));
        out.extend(tasks.iter().map(|(t, depth)| row(t, *depth, Some(*section))));
    }
    if !a.done.is_empty() {
        out.push(RowSpec::Done(a.done.len(), show_done));
        if show_done {
            out.extend(a.done.iter().take(most_done).map(|t| row(t, 0, None)));
        }
    }
    out
}

/// A due day in a few words: "Today", "Tomorrow", "Yesterday", the weekday
/// within the week ahead, else the date.
pub(super) fn day_text(day: NaiveDate, today: NaiveDate) -> String {
    use chrono::Datelike;
    let noon = crate::calendar::time::day_start(day) + 12 * 3600;
    match (day - today).num_days() {
        -1 => i18n("Yesterday"),
        0 => i18n("Today"),
        1 => i18n("Tomorrow"),
        2..=6 => weekday_name(day),
        _ if day.year() == today.year() => crate::datefmt::day_month(noon),
        _ => crate::datefmt::day_month_year(noon),
    }
}

/// Fill `list` with `new` in place of `old`, the scroll where it was and the
/// keyboard on the same task, or where that task was.
pub(super) fn fill(
    list: &gtk::ListBox,
    scroller: &gtk::ScrolledWindow,
    old: &[RowSpec],
    new: &[RowSpec],
    sender: &relm4::Sender<TaskInput>,
) {
    let focused = list
        .focus_child()
        .and_downcast::<gtk::ListBoxRow>()
        .map(|r| r.index() as usize);
    let at = scroller.vadjustment().value();
    while let Some(row) = list.first_child() {
        list.remove(&row);
    }
    for spec in new {
        list.append(&match spec {
            RowSpec::Heading(s) => heading(*s),
            RowSpec::Task(t) => task_row(t, sender),
            RowSpec::Done(n, open) => done_row(*n, *open),
        });
    }
    if let Some(i) = focused {
        let key = old.get(i).and_then(RowSpec::key);
        let to = key
            .and_then(|k| new.iter().position(|s| s.key() == Some(k)))
            .unwrap_or(i.min(new.len().saturating_sub(1)));
        if let Some(row) = list.row_at_index(to as i32) {
            row.grab_focus();
        }
    }
    // Once the new rows have their heights.
    let adj = scroller.vadjustment();
    gtk::glib::idle_add_local_once(move || adj.set_value(at));
}

fn heading(section: Section) -> gtk::ListBoxRow {
    let label = gtk::Label::new(Some(&match section {
        Section::Overdue => i18n("Overdue"),
        Section::Today => i18n("Today"),
        Section::Tomorrow => i18n("Tomorrow"),
        Section::Week => i18n("This Week"),
        Section::Later => i18n("Later"),
        Section::Undated => i18n("No Due Date"),
    }));
    label.set_xalign(0.0);
    label.add_css_class("heading");
    match section {
        Section::Overdue => label.add_css_class("error"),
        Section::Today => label.add_css_class("accent"),
        _ => {}
    }
    let row = gtk::ListBoxRow::new();
    row.set_activatable(false);
    row.set_focusable(false);
    row.add_css_class("task-heading");
    row.set_child(Some(&label));
    row
}

fn done_row(n: usize, open: bool) -> gtk::ListBoxRow {
    let bx = gtk::Box::new(gtk::Orientation::Horizontal, 6);
    bx.append(&gtk::Image::from_icon_name(if open {
        "pan-down-symbolic"
    } else {
        "pan-end-symbolic"
    }));
    let label = gtk::Label::new(Some(&i18n_f("Completed ({n})", &[("n", &n.to_string())])));
    label.add_css_class("heading");
    bx.append(&label);
    let row = gtk::ListBoxRow::new();
    row.add_css_class("task-heading");
    row.set_child(Some(&bx));
    row
}

fn caption(text: &str) -> gtk::Label {
    let l = gtk::Label::new(Some(text));
    l.set_xalign(0.0);
    l.set_ellipsize(gtk::pango::EllipsizeMode::End);
    l.add_css_class("caption");
    l
}

fn task_row(t: &TaskRow, sender: &relm4::Sender<TaskInput>) -> gtk::ListBoxRow {
    let bx = gtk::Box::new(gtk::Orientation::Horizontal, 10);
    bx.set_margin_start(22 * t.depth.min(4) as i32);
    let check = gtk::CheckButton::new();
    check.add_css_class("selection-mode");
    check.set_valign(gtk::Align::Start);
    check.set_active(t.done);
    check.set_sensitive(t.enabled);
    check.update_property(&[gtk::accessible::Property::Label(&t.title)]);
    check.set_tooltip_text(Some(&if t.done {
        i18n("Mark as Not Completed")
    } else {
        i18n("Mark as Completed")
    }));
    let (s, k) = (sender.clone(), t.key.clone());
    check.connect_toggled(move |c| {
        let _ = s.send(TaskInput::SetDone(k.clone(), c.is_active()));
    });
    bx.append(&check);

    let words = gtk::Box::new(gtk::Orientation::Vertical, 2);
    words.set_hexpand(true);
    words.set_valign(gtk::Align::Center);
    let title = gtk::Label::new(Some(&t.title));
    title.set_xalign(0.0);
    title.set_wrap(true);
    title.set_wrap_mode(gtk::pango::WrapMode::WordChar);
    title.set_lines(3);
    title.set_ellipsize(gtk::pango::EllipsizeMode::End);
    if t.done {
        title.add_css_class("dim-label");
        let attrs = gtk::pango::AttrList::new();
        attrs.insert(gtk::pango::AttrInt::new_strikethrough(true));
        title.set_attributes(Some(&attrs));
    }
    words.append(&title);
    if !t.note.is_empty() && !t.done {
        let note = caption(&t.note);
        note.add_css_class("dim-label");
        words.append(&note);
    }
    if !t.when.is_empty() || t.list.is_some() || t.repeats {
        let line = gtk::Box::new(gtk::Orientation::Horizontal, 6);
        if !t.when.is_empty() {
            let when = caption(&t.when);
            when.set_tooltip_text(Some(&t.whole_date));
            when.add_css_class(if t.late { "error" } else { "dim-label" });
            line.append(&when);
        }
        if t.repeats {
            let icon = gtk::Image::from_icon_name("media-playlist-repeat-symbolic");
            icon.add_css_class("dim-label");
            icon.set_pixel_size(12);
            icon.set_tooltip_text(Some(&i18n("Repeats")));
            line.append(&icon);
        }
        if let Some((name, color)) = &t.list {
            let dot = crate::ui::context_menu::swatch_widget(color, true);
            line.append(&dot);
            let name = caption(name);
            name.add_css_class("dim-label");
            line.append(&name);
        }
        words.append(&line);
    }
    bx.append(&words);

    let row = gtk::ListBoxRow::new();
    row.add_css_class("task-row");
    row.set_child(Some(&bx));
    row.set_activatable(t.enabled);
    if !t.enabled {
        return row;
    }
    let menu = gtk::GestureClick::new();
    menu.set_button(3);
    let (s, k) = (sender.clone(), t.key.clone());
    menu.connect_pressed(move |g, _, x, y| {
        if let Some(w) = g.widget() {
            let _ = s.send(TaskInput::Menu(k.clone(), w, x, y));
        }
    });
    crate::ui::context_menu::hold_for_menu(&row, &menu);
    row.add_controller(menu);
    let keys = gtk::EventControllerKey::new();
    let (s, k) = (sender.clone(), t.key.clone());
    keys.connect_key_pressed(move |_, key, _, _| {
        if key == gtk::gdk::Key::Delete {
            let _ = s.send(TaskInput::Delete(k.clone()));
            return gtk::glib::Propagation::Stop;
        }
        gtk::glib::Propagation::Proceed
    });
    row.add_controller(keys);
    row
}
