//! The files behind what is on screen. A page of the gallery comes without
//! them: each is brought once its card comes into view, from this computer or
//! from the server, and is let go again when the view is far away.
//!
//! Only a few are on their way at a time. So whoever scrolls on has those
//! where they stop next, and not all they passed.

use std::cell::Cell;
use std::collections::{HashMap, HashSet};
use std::ops::Range;
use std::rc::Rc;
use std::sync::Arc;
use std::time::{Duration, Instant};

use adw::prelude::*;
use gtk::glib;
use relm4::ComponentSender;

use super::msg::{row_key, RowKey};
use super::{is_pdf_name, AttachmentsGallery, AttachmentsGalleryWidgets, GalleryInput, GalleryOutput};
use crate::models::{Attachment, GalleryItem};

/// The largest that is brought without being asked for.
const LARGEST: u64 = 6 << 20;
/// So many messages, or so much, are on their way for an account at a time,
/// and half of that is asked for in one go. More is asked for once half is
/// there: each time costs a way to the server and back.
const AT_ONCE: usize = 8;
const AT_ONCE_BYTES: u64 = 6 << 20;
/// The same for those that are not on screen yet, and for all while the view
/// goes on moving. It is less, as those where it stops wait for them first.
const SOON: usize = 4;
const SOON_BYTES: u64 = 2 << 20;
/// When one that did not come may be asked for again.
const AGAIN: Duration = Duration::from_secs(60);
/// What the files held may weigh, each with as much as its picture takes.
const HELD: u64 = 128 << 20;
const PICTURE: u64 = 1 << 20;
/// How many past the open file are brought for whoever steps on to them, and
/// how many before it.
const NEXT: usize = 6;
const LAST: usize = 2;
/// What is on screen is looked at once it has kept still for so long, or has
/// not for this long: what only flies past is not worth bringing.
const STILL: Duration = Duration::from_millis(110);
const LONGEST: Duration = Duration::from_millis(450);
/// Seen to change twice within the first, the view is moving, and is taken to
/// be for the second.
const MOVES: Duration = Duration::from_millis(800);
const SETTLES: Duration = Duration::from_millis(250);

/// Account, folder and message.
type Mail = (u32, String, u32);

fn mail_of(item: &GalleryItem) -> Mail {
    (item.account_id, item.folder_path.clone(), item.uid)
}

/// Whether its card has a use for the file: for its picture, or as it is here
/// anyway, to have it at hand.
fn wanted(item: &GalleryItem) -> bool {
    let shows = item.is_image() || is_pdf_name(&item.name);
    item.data.is_none() && item.size <= LARGEST && (shows || item.downloaded)
}

/// Which of the files of its message it is. The scan numbers them as the
/// server describes the message and the fetch as the parser finds them, which
/// need not agree: then the name decides.
fn file_of<'a>(item: &GalleryItem, files: &'a [Attachment]) -> Option<&'a Attachment> {
    let same = |a: &&Attachment| a.name == item.name;
    files.get(item.index as usize).filter(same).or_else(|| files.iter().find(same))
}

#[derive(Default)]
pub(super) struct Coming {
    /// Those on screen, by their place on the list.
    seen: Range<usize>,
    /// When those last became others, and until when they are taken to go on
    /// doing so.
    changed: Option<Instant>,
    moving: Option<Instant>,
    /// The view is a table, which has no pictures: only what is here already
    /// is of use, and what is next to the open file.
    plain: bool,
    /// The messages asked for, since when, and how much is on its way; `None`
    /// once the answer was that there is nothing.
    asked: HashMap<Mail, (Instant, Option<u64>)>,
}

impl Coming {
    fn see(&mut self, seen: Range<usize>, now: Instant) {
        if self.seen == seen {
            return;
        }
        self.seen = seen;
        let before = self.changed.replace(now);
        self.moving = before.filter(|b| now.duration_since(*b) < MOVES).map(|_| now + SETTLES);
    }

    /// The places with a use for their files, the most urgent first: what is
    /// the open one and what is on screen, then those next to the open one,
    /// as much again further on and half of that back. And how many of them
    /// are looked at right now.
    fn order(&self, open: Option<usize>, count: usize) -> (Vec<usize>, usize) {
        let Range { start, end } = self.seen.clone();
        let many = end.saturating_sub(start);
        let on = open.map_or(0..0, |o| o..o + 1);
        let near = open.map_or(0..0, |o| o + 1..o + NEXT + 1);
        let before = open.map_or(0..0, |o| o.saturating_sub(LAST)..o);
        let mut had = HashSet::new();
        let mut order: Vec<usize> = on.chain(start..end).filter(|i| *i < count && had.insert(*i)).collect();
        let now = order.len();
        let soon = [near, before, end..end + many, start.saturating_sub(many / 2)..start];
        order.extend(soon.into_iter().flatten().filter(|i| *i < count && had.insert(*i)));
        (order, now)
    }

    /// What to ask for now: account, folder and messages.
    fn next(&mut self, items: &[GalleryItem], open: Option<usize>, now: Instant) -> Vec<(u32, String, Vec<u32>)> {
        self.asked.retain(|_, (since, _)| now.duration_since(*since) < AGAIN);
        let mut waiting: HashMap<u32, (usize, u64)> = HashMap::new();
        for ((account, ..), (_, bytes)) in &self.asked {
            if let Some(bytes) = bytes {
                let (many, much) = waiting.entry(*account).or_default();
                (*many, *much) = (*many + 1, *much + bytes);
            }
        }
        let half = |(many, much): (usize, u64)| many > AT_ONCE / 2 || much > AT_ONCE_BYTES / 2;
        let mut enough: HashSet<u32> = waiting.iter().filter(|(_, w)| half(**w)).map(|(a, _)| *a).collect();
        let busy: HashSet<u32> = waiting.iter().filter(|(_, (many, _))| *many > SOON / 2).map(|(a, _)| *a).collect();
        let mut batches: Vec<(Mail, Vec<u32>, u64)> = Vec::new();
        let near = open.map_or(0..0, |o| o.saturating_sub(LAST)..o + NEXT + 1);
        let of_use = |at: usize| wanted(&items[at]) && (!self.plain || items[at].downloaded || near.contains(&at));
        let moving = self.moving.is_some_and(|until| now < until);
        let (order, looked_at) = self.order(open, items.len());
        for (at, item) in order.iter().enumerate().filter(|(_, i)| of_use(**i)).map(|(at, i)| (at, &items[*i])) {
            let mail = mail_of(item);
            if moving && at >= looked_at {
                break;
            }
            let later = moving || at >= looked_at;
            if enough.contains(&mail.0) || self.asked.contains_key(&mail) || later && busy.contains(&mail.0) {
                continue;
            }
            let (most, most_bytes) = if later { (SOON, SOON_BYTES) } else { (AT_ONCE, AT_ONCE_BYTES) };
            let (many, much) = waiting.entry(mail.0).or_default();
            // One is always let through, however large. The next in line does
            // not go before it.
            if *many >= most || (*many > 0 && *much + item.size > most_bytes) {
                enough.insert(mail.0);
                continue;
            }
            (*many, *much) = (*many + 1, *much + item.size);
            let fits = batches.iter_mut().find(|((account, path, _), uids, bytes)| {
                (*account, path) == (mail.0, &mail.1) && !half((uids.len() + 1, *bytes + item.size))
            });
            match fits {
                Some((_, uids, bytes)) => {
                    uids.push(mail.2);
                    *bytes += item.size;
                }
                None => batches.push((mail.clone(), vec![mail.2], item.size)),
            }
            self.asked.insert(mail, (now, Some(item.size)));
        }
        batches.into_iter().map(|((account, path, _), uids, _)| (account, path, uids)).collect()
    }

    /// An answer came. If it left something wanting it is not asked for
    /// again at once.
    fn answered(&mut self, mail: Mail, wanting: bool, now: Instant) {
        if wanting {
            self.asked.insert(mail, (now, None));
        } else {
            self.asked.remove(&mail);
        }
    }

    /// Let go of files until what is held is little enough, the farthest from
    /// the screen first. Which ones went.
    fn trim(&self, items: &mut [GalleryItem], open: Option<usize>) -> Vec<usize> {
        let weight = |i: &GalleryItem| i.data.as_ref().map_or(0, |d| d.len() as u64 + PICTURE);
        let mut held: u64 = items.iter().map(weight).sum();
        if held <= HELD {
            return Vec::new();
        }
        let near: HashSet<usize> = self.order(open, items.len()).0.into_iter().collect();
        let mut far: Vec<usize> = (0..items.len()).filter(|i| items[*i].data.is_some() && !near.contains(i)).collect();
        far.sort_by_key(|i| std::cmp::Reverse(i.abs_diff(self.seen.start)));
        let mut gone = Vec::new();
        for i in far {
            if held <= HELD {
                break;
            }
            held -= weight(&items[i]);
            items[i].data = None;
            gone.push(i);
        }
        gone
    }
}

/// Look at what is on screen once the views have been scrolled, or filled.
pub(super) fn wire(widgets: &AttachmentsGalleryWidgets, sender: &ComponentSender<AttachmentsGallery>) {
    for list in [widgets.flow.upcast_ref::<gtk::Widget>(), widgets.table.upcast_ref()] {
        let Some(view) = list.ancestor(gtk::ScrolledWindow::static_type()).and_downcast::<gtk::ScrolledWindow>() else {
            continue;
        };
        // When it began to move, and when it last did.
        let moved: Rc<Cell<Option<(Instant, Instant)>>> = Rc::default();
        let sender = sender.clone();
        let look = move || {
            let now = Instant::now();
            let began = moved.get().map(|(began, _)| began);
            moved.set(Some((began.unwrap_or(now), now)));
            if began.is_some() {
                return;
            }
            let (moved, sender) = (moved.clone(), sender.clone());
            glib::timeout_add_local(STILL / 3, move || {
                if moved.get().is_some_and(|(began, last)| last.elapsed() < STILL && began.elapsed() < LONGEST) {
                    return glib::ControlFlow::Continue;
                }
                moved.set(None);
                sender.input(GalleryInput::Look);
                glib::ControlFlow::Break
            });
        };
        let too = look.clone();
        let along = view.vadjustment();
        along.connect_value_changed(move |_| look());
        along.connect_changed(move |_| too());
    }
}

impl AttachmentsGallery {
    /// These are on screen, in Holo Mode.
    pub(super) fn on_in_view(&mut self, seen: Range<usize>) {
        if self.staged.on {
            self.coming.see(seen, Instant::now());
        }
    }

    /// The same for the window.
    pub(super) fn look(&mut self) {
        if !self.staged.on {
            self.coming.see(self.on_screen(), Instant::now());
        }
    }

    fn cell(&self, index: usize) -> Option<gtk::Widget> {
        match self.view_table {
            true => self.table.row_at_index(index as i32).and_upcast(),
            false => self.flow.child_at_index(index as i32).and_upcast(),
        }
    }

    fn on_screen(&self) -> Range<usize> {
        let view = self.cell(0).filter(|c| c.is_mapped()).and_then(|c| c.ancestor(gtk::ScrolledWindow::static_type()));
        let Some(view) = view else { return 0..0 };
        // They follow each other down the view, so that looking at a few of
        // them finds the first and the last.
        let edge = |past: &dyn Fn(f32, f32) -> bool| {
            let (mut from, mut to) = (0, self.all_items.len());
            while from < to {
                let middle = (from + to) / 2;
                match self.cell(middle).and_then(|c| c.compute_bounds(&view)) {
                    Some(b) if past(b.y(), b.y() + b.height()) => from = middle + 1,
                    _ => to = middle,
                }
            }
            from
        };
        let height = view.height() as f32;
        // Of a cell cut off at the top the words are last to go, and those
        // are there.
        edge(&|top, bottom| top + bottom <= 0.0)..edge(&|top, _| top < height)
    }

    /// Ask for what is missing on screen and next to it.
    pub(super) fn bring(&mut self, sender: &ComponentSender<Self>) {
        self.coming.plain = self.view_table && !self.staged.on;
        for (account_id, folder_path, uids) in self.coming.next(&self.all_items, self.preview, Instant::now()) {
            let _ = sender.output(GalleryOutput::Previews { account_id, folder_path, uids });
        }
    }

    pub(super) fn on_previewed(&mut self, mail: Mail, items: &[Attachment], sender: &ComponentSender<Self>) {
        let filled = self.fill(&mail, items);
        let wanting = self.all_items.iter().any(|i| wanted(i) && mail_of(i) == mail);
        self.coming.answered(mail, wanting, Instant::now());
        // The one that is open waited for it too.
        if self.preview.is_some_and(|open| filled.contains(&open)) && self.preview_texture.is_none() {
            self.staged.hold();
            self.refresh_preview(sender);
        }
        self.draw_again(&filled, sender);
        self.let_go(sender);
    }

    /// Give each row of a message its file. Which ones got one.
    pub(super) fn fill(&mut self, mail: &Mail, items: &[Attachment]) -> Vec<usize> {
        let of_it = |i: &GalleryItem| {
            i.data.is_none() && (i.account_id, &i.folder_path, i.uid) == (mail.0, &mail.1, mail.2)
        };
        let give = |row: &mut GalleryItem| {
            let found = file_of(row, items);
            if let Some(found) = found {
                row.data = Some(found.data.clone());
                row.size = found.data.len() as u64;
                row.downloaded = true;
            }
            found.is_some()
        };
        for row in self.versions.lists.values_mut().flatten().filter(|i| of_it(i)) {
            give(row);
        }
        let mut filled = Vec::new();
        for (at, row) in self.all_items.iter_mut().enumerate().filter(|(_, i)| of_it(i)) {
            if give(row) {
                filled.push(at);
            }
        }
        filled
    }

    /// The list was read anew: what is known of its files stays.
    pub(super) fn keep_files(&self, items: &mut [GalleryItem]) {
        let mut held: HashMap<RowKey, Arc<[u8]>> =
            self.all_items.iter().filter_map(|i| Some((row_key(i), i.data.clone()?))).collect();
        if held.is_empty() {
            return;
        }
        for item in items.iter_mut().filter(|i| i.data.is_none()) {
            item.data = held.remove(&row_key(item));
        }
    }

    pub(super) fn let_go(&mut self, sender: &ComponentSender<Self>) {
        let gone = self.coming.trim(&mut self.all_items, self.preview);
        self.draw_again(&gone, sender);
    }

    /// Make the cells of these again, the rest and the scroll untouched.
    fn draw_again(&mut self, cells: &[usize], sender: &ComponentSender<Self>) {
        if cells.is_empty() || self.staged.waits() {
            return;
        }
        for at in cells {
            if self.view_table {
                self.rebuild_row(*at, sender);
            } else {
                self.rebuild_cell(*at, sender);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn item(account_id: u32, folder: &str, uid: u32, name: &str, size: u64) -> GalleryItem {
        GalleryItem {
            account_id,
            folder_path: folder.into(),
            folder_name: folder.into(),
            uid,
            index: 0,
            name: name.into(),
            size,
            downloaded: false,
            from_name: String::new(),
            subject: String::new(),
            timestamp: 0,
            data: None,
            versions: 1,
            version_key: String::new(),
        }
    }

    fn list(n: u32) -> Vec<GalleryItem> {
        (0..n).map(|i| item(1, "INBOX", i, "photo.jpg", 100_000)).collect()
    }

    fn uids(asked: &[(u32, String, Vec<u32>)]) -> Vec<u32> {
        asked.iter().flat_map(|(_, _, u)| u.clone()).collect()
    }

    #[test]
    fn what_is_on_screen_comes_first() {
        let (items, now) = (list(100), Instant::now());
        let mut coming = Coming { seen: 40..48, ..Default::default() };
        let asked = coming.next(&items, None, now);
        assert_eq!(uids(&asked), (40..48).collect::<Vec<_>>());
        assert!(asked.iter().all(|(_, _, u)| u.len() <= AT_ONCE / 2));
        assert!(coming.next(&items, None, now).is_empty(), "enough are on their way");
        // Scrolled far away meanwhile: what was passed is not asked for.
        coming.seen = 80..86;
        coming.answered((1, "INBOX".into(), 40), false, now);
        assert!(coming.next(&items, None, now).is_empty(), "one alone is not worth the way");
        for uid in 41..44 {
            coming.answered((1, "INBOX".into(), uid), false, now);
        }
        assert_eq!(uids(&coming.next(&items, None, now)), vec![80, 81, 82, 83]);
    }

    #[test]
    fn what_is_not_on_screen_yet_comes_when_there_is_little_else() {
        let (mut items, now) = (list(100), Instant::now());
        let mut coming = Coming { seen: 40..43, ..Default::default() };
        assert_eq!(uids(&coming.next(&items, None, now)), vec![40, 41, 42, 43], "one more than is on screen");
        assert!(coming.next(&items, None, now).is_empty());
        // On screen after a long way: it does not wait for those.
        coming.seen = 80..90;
        assert_eq!(uids(&coming.next(&items, None, now)), vec![80, 81, 82, 83]);
        // The open one goes first, and of large ones only one is on its way.
        items.iter_mut().for_each(|i| i.size = 3 << 19);
        items[7].data = Some(vec![0u8; 1].into());
        let mut coming = Coming { seen: 7..8, ..Default::default() };
        assert_eq!(uids(&coming.next(&items, Some(20), now)), vec![20]);
    }

    #[test]
    fn little_is_asked_for_while_the_view_moves() {
        let (items, now) = (list(200), Instant::now());
        let mut coming = Coming::default();
        coming.see(0..20, now);
        assert_eq!(coming.next(&items, None, now).iter().map(|(_, _, u)| u.len()).sum::<usize>(), AT_ONCE);
        coming.asked.clear();
        let later = now + MOVES / 2;
        coming.see(60..80, later);
        assert_eq!(uids(&coming.next(&items, None, later)), vec![60, 61, 62, 63]);
        // It stopped there, and the answers find that out.
        let stopped = later + SETTLES;
        coming.see(60..80, stopped);
        coming.answered((1, "INBOX".into(), 60), true, stopped);
        assert_eq!(uids(&coming.next(&items, None, stopped)), vec![64, 65, 66, 67, 68]);
    }

    #[test]
    fn a_table_only_has_what_is_here_already() {
        let (mut items, now) = (list(20), Instant::now());
        items[4].downloaded = true;
        let mut coming = Coming { seen: 0..20, plain: true, ..Default::default() };
        assert_eq!(uids(&coming.next(&items, None, now)), vec![4]);
        assert_eq!(uids(&coming.next(&items, Some(12), now))[..2], [12, 10], "and those next to the open one");
    }

    #[test]
    fn large_ones_come_a_few_at_a_time() {
        let (mut items, now) = (list(20), Instant::now());
        for i in &mut items {
            i.size = 5 << 19;
        }
        let mut coming = Coming { seen: 0..10, ..Default::default() };
        assert_eq!(coming.next(&items, None, now).len(), 2, "each on its own");
        assert!(coming.next(&items, None, now).is_empty());
        coming.answered((1, "INBOX".into(), 0), false, now);
        items[0].data = Some(vec![0u8; 1].into());
        assert_eq!(uids(&coming.next(&items, None, now)), vec![2]);
    }

    #[test]
    fn a_message_with_several_files_is_asked_for_once() {
        let items: Vec<_> = (0..5).map(|i| item(1, "INBOX", 7, &format!("{i}.png"), 10)).collect();
        let mut coming = Coming { seen: 0..5, ..Default::default() };
        assert_eq!(coming.next(&items, None, Instant::now()), vec![(1, "INBOX".to_string(), vec![7])]);
    }

    #[test]
    fn files_of_one_name_are_told_apart() {
        let file = |name: &str, data: &[u8]| Attachment { name: name.into(), data: data.to_vec().into() };
        let files = [file("image.png", b"a"), file("image.png", b"b"), file("c.pdf", b"c")];
        let row = |index, name| GalleryItem { index, ..item(1, "INBOX", 7, name, 1) };
        let got = |index, name| file_of(&row(index, name), &files).map(|f| f.data.to_vec());
        assert_eq!((got(0, "image.png"), got(1, "image.png")), (Some(b"a".to_vec()), Some(b"b".to_vec())));
        assert_eq!((got(3, "c.pdf"), got(0, "d.pdf")), (Some(b"c".to_vec()), None), "numbered another way");
        assert_ne!(row_key(&row(0, "image.png")), row_key(&row(1, "image.png")));
    }

    #[test]
    fn each_account_and_folder_is_asked_on_its_own() {
        let items = vec![item(1, "INBOX", 1, "a.png", 9), item(2, "INBOX", 1, "b.png", 9), item(1, "Work", 1, "c.pdf", 9)];
        let mut coming = Coming { seen: 0..3, ..Default::default() };
        assert_eq!(coming.next(&items, None, Instant::now()).len(), 3);
    }

    #[test]
    fn only_what_has_a_picture_or_is_here_is_brought() {
        let mut items = vec![item(1, "A", 1, "a.zip", 9), item(1, "A", 2, "b.jpg", LARGEST + 1), item(1, "A", 3, "c.zip", 9)];
        items[2].downloaded = true;
        let mut coming = Coming { seen: 0..3, ..Default::default() };
        assert_eq!(uids(&coming.next(&items, None, Instant::now())), vec![3]);
    }

    #[test]
    fn one_that_did_not_come_is_left_alone_for_a_while() {
        let (items, now) = (list(1), Instant::now());
        let mut coming = Coming { seen: 0..1, ..Default::default() };
        assert_eq!(coming.next(&items, None, now).len(), 1);
        coming.answered((1, "INBOX".into(), 0), true, now);
        assert!(coming.next(&items, None, now + AGAIN / 2).is_empty());
        assert_eq!(coming.next(&items, None, now + AGAIN).len(), 1);
    }

    #[test]
    fn files_far_from_the_screen_are_let_go() {
        let mut items = list(400);
        for i in &mut items {
            i.data = Some(vec![0u8; 16].into());
        }
        let coming = Coming { seen: 300..320, ..Default::default() };
        let gone = coming.trim(&mut items, Some(5));
        assert!(gone.contains(&0) && gone.len() > 150);
        assert!((0..400).all(|i| gone.contains(&i) == items[i].data.is_none()));
        assert!(coming.order(Some(5), 400).0.iter().all(|i| items[*i].data.is_some()));
        assert!(coming.trim(&mut items, Some(5)).is_empty());
    }
}
