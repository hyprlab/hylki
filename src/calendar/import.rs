//! An `.ics` file on its way into a calendar: read once, shown to the user
//! as the events it holds (#862), then added.

use std::sync::Arc;

use super::copy;
use super::edit::{new_uid, Change};
use super::model::{Book, Comp, Occ};
use super::store::{apply, load, Backend, CalInfo};
use super::time::Zones;
use super::tree::Node;

/// What a calendar file holds that a calendar can take.
#[derive(Debug, Clone)]
pub(crate) struct IcsFile {
    /// The events, series masters and changed occurrences alike.
    parts: Vec<Node>,
    zones: Vec<Node>,
    /// An invitation: its meeting is kept by whoever sent it.
    invitation: bool,
}

/// One event or series of a file, for showing before it is added.
#[derive(Debug, Clone)]
pub(crate) struct Entry {
    pub(crate) comp: Arc<Comp>,
    /// Its first time; `None` for a file's event with no start.
    pub(crate) first: Option<Occ>,
}

impl IcsFile {
    /// Read `text`, or `None` when it holds no events.
    pub(crate) fn read(backend: Backend, text: &str) -> Option<IcsFile> {
        let mut file = IcsFile {
            parts: Vec::new(),
            zones: Vec::new(),
            invitation: false,
        };
        for node in Node::parse_all(text) {
            file.invitation |= node.text("METHOD").eq_ignore_ascii_case("REQUEST");
            let parts = if node.name == "VCALENDAR" {
                node.children
            } else {
                vec![node]
            };
            for part in parts {
                match part.name.as_str() {
                    // EDS keeps events and tasks apart, and refuses a task
                    // in a calendar of events.
                    "VTODO" if backend == Backend::Eds => {}
                    "VEVENT" | "VTODO" => {
                        let mut part = part.tidied();
                        if part.text("UID").is_empty() {
                            part.replace(format!("UID:{}", new_uid()));
                        }
                        file.parts.push(part);
                    }
                    "VTIMEZONE" => file.zones.push(part),
                    _ => {}
                }
            }
        }
        (!file.parts.is_empty()).then_some(file)
    }

    /// The same file, known to be an invitation: the mail it came in may be
    /// all that says so.
    pub(crate) fn invited(mut self) -> IcsFile {
        self.invitation = true;
        self
    }

    /// The events, the earliest first, a series once.
    pub(crate) fn entries(&self) -> Vec<Entry> {
        let mut zones = Zones::default();
        for z in &self.zones {
            zones.learn(z);
        }
        let mut all = Book::default();
        for comp in self.parts.iter().filter_map(Comp::read) {
            all.add(comp);
        }
        let mut out: Vec<Entry> = all
            .series
            .into_iter()
            .filter_map(|(uid, series)| {
                let comp = series.master.clone().or_else(|| series.changed.first().cloned())?;
                let start = comp.anchor().map(|a| zones.unix(a));
                let one = Book {
                    series: [(uid, series)].into(),
                };
                let first = start.and_then(|t| {
                    one.occurrences("", &mut zones, t - 86_400, t + 2 * 86_400)
                        .into_iter()
                        .min_by_key(|o| o.start)
                });
                Some(Entry { comp, first })
            })
            .collect();
        out.sort_by_cached_key(|e| {
            let start = e.first.as_ref().map_or(i64::MAX, |o| o.start);
            (start, e.comp.summary.clone(), e.comp.uid.clone())
        });
        out
    }

    /// Add every event to `cal`. One already there (by UID) is replaced, so
    /// importing twice is safe.
    pub(crate) fn add_to(&self, backend: Backend, cal: &CalInfo) -> Result<(), String> {
        if backend == Backend::Eds {
            super::eds_cal::add_zones(cal, &self.zones);
        }
        // A calendar with an address tells its own meetings from others'.
        let parts = if self.invitation && cal.address.is_none() {
            self.as_copies(&load(backend, cal)?.book)
        } else {
            self.parts.clone()
        };
        let changes: Vec<Change> = parts.into_iter().map(Change::Create).collect();
        apply(backend, cal, &changes)
    }

    /// The events as copies of meetings kept elsewhere, but for those
    /// `there` has as meetings of its own.
    fn as_copies(&self, there: &Book) -> Vec<Node> {
        let mut parts = self.parts.clone();
        for p in &mut parts {
            copy::mark(p, copy::would_be(there, &p.text("UID")));
        }
        parts
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_import_leaves_out_what_a_server_refuses() {
        let node = Node::parse(
            "BEGIN:VEVENT\nUID:a@b\nSUMMARY:Termin\nRRULE:\nGEO:\nLOCATION;LANGUAGE=de: \n\
             a stray line\nTel 069: 1234\nX-NOTE:kept\nBEGIN:VALARM\nACTION:DISPLAY\nTRIGGER:\nEND:VALARM\n\
             BEGIN:VALARM\nACTION:DISPLAY\nTRIGGER:-PT15M\nEND:VALARM\nEND:VEVENT\n",
        )
        .unwrap()
        .tidied();
        assert_eq!(node.lines, ["UID:a@b", "SUMMARY:Termin", "X-NOTE:kept"]);
        assert_eq!(node.children.len(), 1);
        assert_eq!(node.children[0].text("TRIGGER"), "-PT15M");
    }

    /// #933: what an invitation adds is a copy, whoever organizes it.
    #[test]
    fn an_invitation_adds_copies_but_not_of_what_is_kept_here() {
        let text = "BEGIN:VCALENDAR\nMETHOD:REQUEST\nBEGIN:VEVENT\nUID:a\nEND:VEVENT\n\
            BEGIN:VEVENT\nUID:b\nEND:VEVENT\nEND:VCALENDAR\n";
        let file = IcsFile::read(Backend::Files, text).unwrap();
        assert!(file.invitation);
        let here = Book::read(&["BEGIN:VEVENT\nUID:b\nEND:VEVENT\n".to_string()], &mut Zones::default());
        let marked = |there: &Book| -> Vec<bool> {
            file.as_copies(there).iter().map(|n| copy::is_copy(&Comp::read(n).unwrap())).collect()
        };
        assert_eq!(marked(&Book::default()), [true, true]);
        assert_eq!(marked(&here), [true, false]);
        // A calendar saved to a file and read back is the user's own.
        let saved = IcsFile::read(Backend::Files, &text.replace("METHOD:REQUEST\n", "")).unwrap();
        assert!(!saved.invitation && saved.invited().invitation);
    }

    #[test]
    fn a_file_is_shown_as_the_events_it_adds() {
        let text = "BEGIN:VCALENDAR\nVERSION:2.0\n\
            BEGIN:VTIMEZONE\nTZID:Office\nBEGIN:STANDARD\nDTSTART:19700101T000000\n\
            TZOFFSETFROM:+0300\nTZOFFSETTO:+0300\nEND:STANDARD\nEND:VTIMEZONE\n\
            BEGIN:VEVENT\nUID:b\nSUMMARY:Weekly\nDTSTART:20270112T090000Z\nDTEND:20270112T100000Z\n\
            RRULE:FREQ=WEEKLY\nEND:VEVENT\n\
            BEGIN:VEVENT\nUID:b\nSUMMARY:Weekly, moved\nRECURRENCE-ID:20270119T090000Z\n\
            DTSTART:20270119T110000Z\nDTEND:20270119T120000Z\nEND:VEVENT\n\
            BEGIN:VEVENT\nSUMMARY:No id\nDTSTART;TZID=Office:20270111T090000\nEND:VEVENT\n\
            BEGIN:VEVENT\nUID:c\nSUMMARY:No start\nEND:VEVENT\n\
            BEGIN:VTODO\nUID:t\nSUMMARY:A task\nEND:VTODO\nEND:VCALENDAR\n";
        let file = IcsFile::read(Backend::Eds, text).unwrap();
        let entries = file.entries();
        let names: Vec<&str> = entries.iter().map(|e| e.comp.summary.as_str()).collect();
        assert_eq!(names, ["No id", "Weekly", "No start"]);
        // 09:00 in a zone only the file knows, three hours ahead of UTC.
        assert_eq!(entries[0].first.as_ref().unwrap().start, 1_799_647_200);
        assert_eq!(entries[1].first.as_ref().unwrap().start, 1_799_744_400);
        assert!(entries[1].comp.rrule.is_some());
        assert!(entries[2].first.is_none());
        assert_eq!(file.parts.len(), 4);
        assert!(IcsFile::read(Backend::Eds, "BEGIN:VTODO\nUID:t\nEND:VTODO\n").is_none());
        assert!(IcsFile::read(Backend::Files, "not a calendar").is_none());
    }
}
