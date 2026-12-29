//! The page's reading and writing: the calendars listed and loaded off the
//! UI thread, a calendar read again when EDS says it changed, and each
//! change shown at once, written in the background, and undoable.

use std::time::{Duration as StdDuration, Instant};

use adw::prelude::*;
use gtk::glib;
use relm4::prelude::*;

use super::{CalendarInput, CalendarOutput, CalendarPage, Cmd};
use crate::calendar::edit::Change;
use crate::calendar::store::{self, CalInfo, Loaded};
use crate::i18n::{i18n, i18n_f, ni18n_f};

/// What undoes the last change: the changes that put things back, in the
/// calendar they go to.
#[derive(Debug, Clone)]
pub(crate) struct Undo {
    pub(crate) calendar: String,
    pub(crate) changes: Vec<Change>,
    /// Occurrences deleted as a guest, shown again.
    pub(crate) dropped: Option<crate::calendar::prefs::Dropped>,
}

/// An occurrence just deleted, watched for in the reads that follow: a
/// server can take a change without an error and hand the event back,
/// as Google does with one a guest deletes from a meeting (#815).
#[derive(Debug, Clone)]
pub(crate) struct Removing {
    pub(crate) calendar: String,
    pub(crate) uid: String,
    /// The occurrence, or empty for the whole event.
    pub(crate) rid: String,
    /// Where it was (Unix seconds), to find it again.
    pub(crate) start: i64,
    pub(crate) end: i64,
    pub(crate) title: String,
    pub(crate) since: Instant,
    /// When the deletion was written: only a read begun after it counts.
    pub(crate) written: Option<Instant>,
}

/// How long after a deletion a read that still has the event counts as the
/// server putting it back: EDS reads the server's copy straight after
/// writing, and a slow server may take a while.
const REMOVAL_WATCH: StdDuration = StdDuration::from_secs(60);

/// How long the calendar list is trusted before a visit lists it again.
const LIST_AGAIN: StdDuration = StdDuration::from_secs(20);

/// Read `cal` in the background, then its events' colors where they are
/// kept elsewhere (Google's), so that a slow answer holds nothing up.
fn read(backend: store::Backend, cal: CalInfo, s: relm4::Sender<Cmd>) {
    std::thread::spawn(move || {
        let r = store::load(backend, &cal);
        let _ = s.send(Cmd::Loaded(cal.uid.clone(), r));
        sync_colors(backend, &cal, &s);
    });
}

fn sync_colors(backend: store::Backend, cal: &CalInfo, s: &relm4::Sender<Cmd>) {
    if store::sync_colors(backend, cal) {
        let _ = s.send(Cmd::Changed(cal.uid.clone()));
    }
}

impl CalendarPage {
    pub(super) fn on_shown(&mut self, sender: &ComponentSender<Self>) {
        let stale = self.listed_at.is_none_or(|t| t.elapsed() >= LIST_AGAIN);
        if stale {
            self.list(sender, false);
        }
        self.want_tasks(sender);
        self.refresh();
        let views = self.parts.views.clone();
        gtk::glib::idle_add_local_once(move || {
            views.grab_focus();
        });
    }

    /// List the calendars again; with `reload`, read every one again too
    /// and ask the servers for what changed.
    pub(super) fn list(&mut self, sender: &ComponentSender<Self>, reload: bool) {
        self.listed_at = Some(Instant::now());
        if reload {
            self.loaded.clear();
        }
        self.parts.spinner.set_visible(true);
        self.parts.spinner.set_tooltip_text(Some(&i18n("Loading the calendar list")));
        let backend = self.backend;
        let names = self.names.clone();
        let s = sender.command_sender().clone();
        std::thread::spawn(move || {
            let r = store::calendars(backend, names);
            let _ = s.send(Cmd::Calendars(r));
        });
        if reload {
            let backend = self.backend;
            let cals = self.calendars.clone();
            std::thread::spawn(move || {
                for c in &cals {
                    store::refresh(backend, c);
                }
            });
        }
    }

    pub(super) fn on_calendars(&mut self, r: Result<Vec<CalInfo>, String>, sender: &ComponentSender<Self>) {
        let cals = match r {
            Ok(c) => c,
            Err(e) => {
                self.imports.clear();
                self.parts.spinner.set_visible(false);
                let _ = sender.output(CalendarOutput::Notice {
                    text: i18n_f("Could not read the calendars: {e}", &[("e", &e)]),
                    error: true,
                });
                return;
            }
        };
        let first_time = self.calendars.is_empty();
        // Gone calendars go from the views; new ones are read.
        let uids: Vec<String> = cals.iter().map(|c| c.uid.clone()).collect();
        self.loaded.retain(|u, _| uids.contains(u));
        self.calendars = cals.into_iter().filter(|c| !c.tasks).collect();
        {
            let mut ctx = self.ctx.borrow_mut();
            ctx.colors = self
                .calendars
                .iter()
                .map(|c| (c.uid.clone(), super::paint::Rgba::hex(&c.color)))
                .collect();
            ctx.writable = self
                .calendars
                .iter()
                .filter(|c| c.writable)
                .map(|c| c.uid.clone())
                .collect();
            ctx.me = super::organizer::with_calendars(std::mem::take(&mut ctx.me), &self.calendars);
        }
        self.parts.side.set_calendars(&self.calendars, &self.hidden);
        let mut pending = Vec::new();
        for c in self.calendars.clone() {
            if self.loaded.contains_key(&c.uid) {
                // A color given at Google moves no revision here.
                let (backend, s) = (self.backend, sender.command_sender().clone());
                std::thread::spawn(move || sync_colors(backend, &c, &s));
                continue;
            }
            self.load(&c, sender);
            pending.push(c.name);
        }
        self.show_loading(&pending);
        if first_time {
            // Ask the servers once a visit's first read is in.
            let backend = self.backend;
            let cals = self.calendars.clone();
            std::thread::spawn(move || {
                for c in &cals {
                    store::refresh(backend, c);
                }
            });
        }
        self.refresh();
        for file in std::mem::take(&mut self.imports) {
            self.import(file, sender);
        }
        let out = sender.output_sender().clone();
        crate::ui::calendar_twins::check(&self.parts.views, move || {
            let _ = out.send(CalendarOutput::AccountsChanged);
        });
    }

    fn load(&self, cal: &CalInfo, sender: &ComponentSender<Self>) {
        read(self.backend, cal.clone(), sender.command_sender().clone());
    }

    pub(super) fn on_loaded(&mut self, uid: String, r: Result<Loaded, String>, sender: &ComponentSender<Self>) {
        self.reloading.remove(&uid);
        match r {
            Ok(l) => {
                if let Some((bus, path)) = &l.watch {
                    self.watch(&uid, bus, path, sender);
                }
                if let Some(w) = l.writable {
                    let mut ctx = self.ctx.borrow_mut();
                    if w {
                        if self.calendars.iter().any(|c| c.uid == uid && c.writable) {
                            ctx.writable.insert(uid.clone());
                        }
                    } else {
                        ctx.writable.remove(&uid);
                    }
                }
                self.errors.remove(&uid);
                self.loaded.insert(uid.clone(), l);
                self.check_removals(&uid, sender);
                self.prune_dropped(&uid);
            }
            Err(e) => {
                tracing::warn!(calendar = %uid, "calendar did not load: {e}");
                self.errors.insert(uid, e);
            }
        }
        let waiting: Vec<String> = self
            .calendars
            .iter()
            .filter(|c| !self.loaded.contains_key(&c.uid) && !self.errors.contains_key(&c.uid))
            .map(|c| c.name.clone())
            .collect();
        self.show_loading(&waiting);
        self.refresh();
        self.delete_unused_meetings(sender);
    }

    /// The spinner stays while any calendar is still being read, and its
    /// tooltip names them, so a slow calendar can be told from a stuck one.
    fn show_loading(&self, names: &[String]) {
        let spinner = &self.parts.spinner;
        spinner.set_visible(!names.is_empty());
        if names.is_empty() {
            spinner.set_tooltip_text(None);
            return;
        }
        let n = u32::try_from(names.len()).unwrap_or(u32::MAX);
        spinner.set_tooltip_text(Some(&ni18n_f(
            "Loading calendar: {names}",
            "Loading calendars: {names}",
            n,
            &[("names", &names.join(", "))],
        )));
    }

    /// Listen for the calendar's revision moving.
    fn watch(&mut self, uid: &str, bus: &str, path: &str, sender: &ComponentSender<Self>) {
        if self.watched.contains_key(uid) {
            return;
        }
        let s = sender.command_sender().clone();
        let id = uid.to_string();
        let sub = store::on_change(bus, path, move || {
            let _ = s.send(Cmd::Changed(id.clone()));
        });
        if let Some(sub) = sub {
            self.watched.insert(uid.to_string(), sub);
        }
    }

    /// Read a changed calendar again, once a burst of changes is over:
    /// the reads that arrive meanwhile are dropped, the one under way
    /// takes them in.
    pub(super) fn on_changed(&mut self, uid: String, sender: &ComponentSender<Self>) {
        if !self.reloading.insert(uid.clone()) {
            return;
        }
        let Some(cal) = self.calendars.iter().find(|c| c.uid == uid).cloned() else {
            self.reloading.remove(&uid);
            return;
        };
        let backend = self.backend;
        let s = sender.command_sender().clone();
        glib::timeout_add_local_once(StdDuration::from_millis(400), move || {
            read(backend, cal, s);
        });
    }

    /// Make `changes` to calendar `uid`: shown at once, written in the
    /// background. `undo` is what puts it back.
    pub(super) fn write(&mut self, uid: &str, changes: Vec<Change>, undo: Option<Undo>, sender: &ComponentSender<Self>) {
        if changes.is_empty() {
            return;
        }
        let meetings = self.meetings_before(uid, &changes);
        if let Some(l) = self.loaded.get_mut(uid) {
            store::apply_local(&mut l.book, &changes);
        }
        self.meetings_left(meetings, sender);
        self.undo = undo;
        self.refresh();
        let Some(cal) = self.calendars.iter().find(|c| c.uid == uid).cloned() else {
            return;
        };
        let backend = self.backend;
        let s = sender.command_sender().clone();
        std::thread::spawn(move || {
            let r = store::apply(backend, &cal, &changes);
            let _ = s.send(Cmd::Written(cal.uid.clone(), r));
        });
    }

    pub(super) fn on_written(&mut self, uid: String, r: Result<(), String>, sender: &ComponentSender<Self>) {
        if let Err(e) = r {
            let name = self
                .calendars
                .iter()
                .find(|c| c.uid == uid)
                .map(CalInfo::full_name)
                .unwrap_or_default();
            let _ = sender.output(CalendarOutput::Notice {
                text: i18n_f(
                    "Could not save the change to {calendar}: {e}",
                    &[("calendar", &name), ("e", &e)],
                ),
                error: true,
            });
            self.undo = None;
            // The error says it already.
            self.removing.retain(|r| r.calendar != uid);
        } else {
            self.tell_meetings(&uid, sender);
            let now = Instant::now();
            let mut watching = false;
            for r in self.removing.iter_mut().filter(|r| r.calendar == uid && r.written.is_none()) {
                r.written = Some(now);
                watching = true;
            }
            // A read already under way began too early to tell.
            if watching && self.reloading.contains(&uid) {
                if let Some(cal) = self.calendars.iter().find(|c| c.uid == uid).cloned() {
                    self.load(&cal, sender);
                }
            }
        }
        // What the calendar holds now: the change as the server kept it,
        // or as it was before a change that failed.
        self.on_changed(uid, sender);
    }

    /// Put the last change back.
    pub(super) fn undo_last(&mut self, sender: &ComponentSender<Self>) {
        let Some(u) = self.undo.take() else {
            return;
        };
        self.removing.retain(|r| r.calendar != u.calendar);
        if let Some(d) = &u.dropped {
            self.set_dropped(|v| v.retain(|x| x != d));
        }
        self.write(&u.calendar, u.changes, None, sender);
    }

    /// Watch for `occ` coming back after it was deleted.
    pub(super) fn expect_gone(&mut self, occ: &crate::calendar::model::Occ, whole: bool) {
        self.removing.retain(|r| r.since.elapsed() < REMOVAL_WATCH);
        self.removing.push(Removing {
            calendar: occ.key.calendar.clone(),
            uid: occ.key.uid.clone(),
            rid: if whole { String::new() } else { occ.key.rid.clone() },
            start: occ.start,
            end: occ.end.max(occ.start + 1),
            title: if occ.comp.summary.is_empty() { i18n("Untitled") } else { occ.comp.summary.clone() },
            since: Instant::now(),
            written: None,
        });
    }

    /// Say so when a calendar just read still has an event deleted from it.
    fn check_removals(&mut self, uid: &str, sender: &ComponentSender<Self>) {
        self.removing.retain(|r| r.since.elapsed() < REMOVAL_WATCH);
        let Some(l) = self.loaded.get_mut(uid) else {
            return;
        };
        let read_at = l.read_at;
        let mut back = Vec::new();
        self.removing.retain(|r| {
            let after = r.written.zip(read_at).is_some_and(|(w, at)| at >= w);
            if r.calendar != uid || !after {
                return true;
            }
            let there = if r.rid.is_empty() {
                l.book.series.contains_key(&r.uid)
            } else {
                l.book
                    .occurrences(uid, &mut l.zones, r.start, r.end)
                    .iter()
                    .any(|o| o.key.uid == r.uid && o.key.rid == r.rid)
            };
            if there {
                back.push(r.title.clone());
            }
            !there
        });
        if back.is_empty() {
            return;
        }
        // Undo would only delete it again.
        if self.undo.as_ref().is_some_and(|u| u.calendar == uid) {
            self.undo = None;
        }
        let name = self
            .calendars
            .iter()
            .find(|c| c.uid == uid)
            .map(CalInfo::full_name)
            .unwrap_or_default();
        for title in back {
            let _ = sender.output(CalendarOutput::Notice {
                text: i18n_f(
                    "Could not delete “{title}”: {calendar} kept it",
                    &[("title", &title), ("calendar", &name)],
                ),
                error: true,
            });
        }
    }

    /// Show a toast that says what was done, with Undo when it can be.
    pub(super) fn done_toast(&self, text: &str, sender: &ComponentSender<Self>) {
        let t = adw::Toast::new(text);
        t.set_timeout(6);
        if self.undo.is_some() {
            t.set_button_label(Some(&i18n("Undo")));
            let s = sender.input_sender().clone();
            t.connect_button_clicked(move |_| {
                let _ = s.send(CalendarInput::Undo);
            });
        }
        self.parts.toasts.add_toast(t);
    }
}
