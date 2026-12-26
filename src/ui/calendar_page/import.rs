//! Importing a calendar file: a dialog showing the events it holds (#862)
//! and asking which calendar takes them.

use adw::prelude::*;
use relm4::prelude::*;

use super::inspect::{line, when_text};
use super::{quick, CalendarOutput, CalendarPage, Cmd};
use crate::calendar::import::{Entry, IcsFile};
use crate::calendar::store::{self, CalInfo};
use crate::i18n::{i18n, i18n_f, ni18n_f};

/// The most events shown one by one: past it a file is a whole calendar,
/// and the count says enough.
const SHOWN: usize = 50;

/// How wide the dialog's content is where the window has the room.
const WIDE: i32 = 460;

impl CalendarPage {
    pub(super) fn import_dialog(&self, sender: &ComponentSender<Self>) {
        let Some(importer) = self.importer(sender) else {
            return;
        };
        let filter = gtk::FileFilter::new();
        filter.set_name(Some(&i18n("Calendar files")));
        filter.add_mime_type("text/calendar");
        filter.add_suffix("ics");
        let filters = gtk::gio::ListStore::new::<gtk::FileFilter>();
        filters.append(&filter);
        let chooser = gtk::FileDialog::new();
        chooser.set_title(&i18n("Import Events"));
        chooser.set_filters(Some(&filters));
        let window = self.parts.views.root().and_downcast::<gtk::Window>();
        chooser.open(window.as_ref(), gtk::gio::Cancellable::NONE, move |r| {
            if let Some(path) = r.ok().and_then(|f| f.path()) {
                importer.ask(Incoming::File(path));
            }
        });
    }

    /// A calendar file opened with Hylki from elsewhere (#767), or an
    /// attachment opened here (#804): the same question as Import Events,
    /// without the file chooser.
    pub(super) fn import(&self, file: Incoming, sender: &ComponentSender<Self>) {
        if let Some(importer) = self.importer(sender) {
            importer.ask(file);
        }
    }

    /// What an import needs, or `None` (and a toast saying so) with no
    /// calendar to import into.
    fn importer(&self, sender: &ComponentSender<Self>) -> Option<Importer> {
        let targets: Vec<CalInfo> = {
            let ctx = self.ctx.borrow();
            self.calendars
                .iter()
                .filter(|c| ctx.writable.contains(&c.uid))
                .cloned()
                .collect()
        };
        if targets.is_empty() {
            self.toast(&i18n("No calendar here takes new events."));
            return None;
        }
        Some(Importer {
            targets,
            default: self.default_calendar_uid(),
            backend: self.backend,
            parent: self.parts.views.clone(),
            cmd: sender.command_sender().clone(),
            out: sender.output_sender().clone(),
        })
    }
}

/// A calendar file to import: one on disk, or an attachment's text.
#[derive(Debug)]
pub(crate) enum Incoming {
    File(std::path::PathBuf),
    /// Read here rather than handed to the desktop, whose calendar
    /// application may be Hylki: the file then came back as a path that
    /// was not always there by the time it was read (#804).
    Text { name: String, text: String },
}

/// An import's question: which calendar takes the file's events.
struct Importer {
    targets: Vec<CalInfo>,
    default: Option<String>,
    backend: store::Backend,
    parent: gtk::Stack,
    cmd: relm4::Sender<Cmd>,
    out: relm4::Sender<CalendarOutput>,
}

impl Importer {
    /// Read `file`, show what it holds, ask which calendar it goes to, and
    /// import it there.
    fn ask(self, file: Incoming) {
        let Importer {
            targets,
            default,
            backend,
            parent,
            cmd,
            out,
        } = self;
        let refuse = |text: String| {
            let _ = out.send(CalendarOutput::Notice { text, error: true });
        };
        let (name, text) = match file {
            Incoming::File(path) => match std::fs::read_to_string(&path) {
                Ok(t) => (path.file_name().map(|n| n.to_string_lossy().into_owned()), t),
                Err(e) => {
                    refuse(i18n_f("Could not read the file: {e}", &[("e", &e.to_string())]));
                    return;
                }
            },
            Incoming::Text { name, text } => (Some(name), text),
        };
        let Some(file) = IcsFile::read(backend, &text) else {
            refuse(i18n("The file holds no events."));
            return;
        };
        let entries = file.entries();
        let count = entries.len();
        let heading = ni18n_f(
            "Import {n} Event",
            "Import {n} Events",
            count as u32,
            &[("n", &count.to_string())],
        );
        // The file's name says which one is being imported: a file opened
        // from Files or a browser arrives with no chooser before it.
        let d = adw::AlertDialog::new(Some(&heading), name.as_deref());
        d.add_response("cancel", &i18n("Cancel"));
        d.add_response("import", &i18n("Import"));
        d.set_response_appearance("import", adw::ResponseAppearance::Suggested);
        d.set_default_response(Some("import"));
        d.set_close_response("cancel");
        d.set_prefer_wide_layout(true);
        let pick = quick::calendar_picker(&targets, default.as_deref().unwrap_or_default());
        pick.set_tooltip_text(Some(&i18n("Calendar")));
        let bx = gtk::Box::new(gtk::Orientation::Vertical, 12);
        bx.append(&pick);
        bx.append(&preview(&entries));
        // The dialog is no wider than its buttons ask, which squeezed the
        // events (#862). Asked on its first frame: a window opened for the
        // file has no width before, and a phone's has no more to give.
        bx.add_tick_callback(|bx, _| {
            let Some(width) = bx.root().map(|w| w.width()).filter(|w| *w > 0) else {
                return gtk::glib::ControlFlow::Continue;
            };
            if width > WIDE + 100 {
                bx.set_width_request(WIDE);
            }
            gtk::glib::ControlFlow::Break
        });
        d.set_extra_child(Some(&bx));
        d.connect_response(Some("import"), move |_, _| {
            let Some(cal) = targets.get(pick.selected() as usize).cloned() else {
                return;
            };
            let (s, out, file) = (cmd.clone(), out.clone(), file.clone());
            std::thread::spawn(move || {
                let (msg, error) = match file.add_to(backend, &cal) {
                    Ok(()) => (
                        ni18n_f(
                            "Imported {n} event into {calendar}",
                            "Imported {n} events into {calendar}",
                            count as u32,
                            &[("n", &count.to_string()), ("calendar", &cal.full_name())],
                        ),
                        false,
                    ),
                    Err(e) => (i18n_f("Could not import: {e}", &[("e", &e)]), true),
                };
                let _ = out.send(CalendarOutput::Notice { text: msg, error });
                let _ = s.send(Cmd::Changed(cal.uid.clone()));
            });
        });
        d.present(Some(&parent));
    }
}

/// The file's events: one in full, several as a list of what and when.
fn preview(entries: &[Entry]) -> gtk::ScrolledWindow {
    let list = gtk::Box::new(gtk::Orientation::Vertical, 14);
    // Clear of the scrollbar, which lies over the text.
    list.set_margin_end(12);
    for e in entries.iter().take(SHOWN) {
        list.append(&event(e, entries.len() == 1));
    }
    if entries.len() > SHOWN {
        let rest = gtk::Label::new(Some(&i18n_f(
            "and {n} more",
            &[("n", &(entries.len() - SHOWN).to_string())],
        )));
        rest.add_css_class("dim-label");
        rest.set_xalign(0.0);
        list.append(&rest);
    }
    let scroller = gtk::ScrolledWindow::new();
    scroller.set_hscrollbar_policy(gtk::PolicyType::Never);
    scroller.set_propagate_natural_height(true);
    scroller.set_max_content_height(300);
    scroller.set_child(Some(&list));
    scroller.add_css_class("calendar-notes");
    scroller
}

/// One event: its title, when, where and how often, and its notes when
/// `whole`.
fn event(e: &Entry, whole: bool) -> gtk::Box {
    let c = &e.comp;
    let bx = gtk::Box::new(gtk::Orientation::Vertical, 6);
    let untitled = i18n("Untitled");
    let title = gtk::Label::new(Some(if c.summary.is_empty() { &untitled } else { &c.summary }));
    title.add_css_class("heading");
    title.set_xalign(0.0);
    title.set_wrap(true);
    title.set_wrap_mode(gtk::pango::WrapMode::WordChar);
    bx.append(&title);
    if let Some(first) = &e.first {
        bx.append(&line("x-office-calendar-symbolic", &when_text(first)));
        if let Some(rule) = &c.rrule {
            let often = super::repeat::describe(rule, first.first_day);
            bx.append(&line("media-playlist-repeat-symbolic", &often));
        }
    }
    if !c.location.is_empty() {
        bx.append(&line("find-location-symbolic", &c.location));
    }
    if whole && !c.description.trim().is_empty() {
        let notes = gtk::Label::new(None);
        notes.set_markup(&crate::mail::markdown::notes_markup(&c.description));
        notes.set_wrap(true);
        notes.set_wrap_mode(gtk::pango::WrapMode::WordChar);
        notes.set_xalign(0.0);
        notes.set_margin_top(4);
        bx.append(&notes);
    }
    bx
}
