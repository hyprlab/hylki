//! What Holo Mode (`ui::holo`) shows of the gallery: its files as tiles on
//! the wall, slips and sheets, and the lightbox, without the ground it has in
//! the window, on the sheet in front.

use std::cell::RefCell;
use std::collections::HashMap;
use std::ops::Range;
use std::rc::Rc;

use adw::prelude::*;
use gtk::gdk;
use relm4::ComponentSender;

use super::msg::{row_key, RowKey};
use super::{AttachmentsGallery, AttachmentsGalleryWidgets, GalleryInput, GalleryOutput};
use crate::i18n::i18n;
use crate::models::GalleryItem;
use crate::ui::context_menu::MenuEntry;
use crate::ui::holo::{key_of, mark_of, ActionGroup, Key, Leaf, Lives, Marks, Page, Shelved};
use crate::ui::reader_swap::ReaderSwap;
use crate::ui::thumbnails::{icon_colors, icon_for, known_thumbnail, spawn_thumbnail_render, thumb_cache_key, thumbnail_texture, Thumbnail};

/// How wide a file's sheet gets.
const WIDE: f32 = 1060.0;

/// What is known of a file's thumbnail.
#[derive(Clone, Copy, Debug, Hash, PartialEq)]
enum Drawn {
    /// It is being drawn.
    Waits,
    /// It was, and is kept under this number.
    Under(u64),
    /// There is none for its kind, or for it.
    Never,
}

pub(super) struct Staged {
    pub(super) swap: ReaderSwap,
    /// Where the lightbox is otherwise.
    pub(super) home: gtk::Box,
    input: relm4::Sender<GalleryInput>,
    /// The lightbox is the stage's: it always has a file, and stays.
    pub(super) on: bool,
    /// Someone looked at the file in it, rather than at all of them.
    picked: bool,
    /// The file that was open as the files were left for another view: they
    /// are all let go then, and read again on the way back.
    left: Option<RowKey>,
    /// The grid behind it is not as the list is by now.
    behind: bool,
    /// The files listed, in order.
    keys: Rc<RefCell<Vec<Key>>>,
    drawn: RefCell<HashMap<Key, Drawn>>,
}

impl Staged {
    pub(super) fn new(sender: &ComponentSender<AttachmentsGallery>) -> Self {
        Self {
            swap: ReaderSwap::new(),
            home: gtk::Box::default(),
            input: sender.input_sender().clone(),
            on: false,
            picked: false,
            left: None,
            behind: false,
            keys: Rc::default(),
            drawn: RefCell::default(),
        }
    }

    /// Make the lightbox a pane that can be taken along.
    pub(super) fn wire(&mut self, widgets: &AttachmentsGalleryWidgets) {
        self.home = widgets.preview_home.clone();
        self.home.remove(&widgets.preview_ground);
        let host = self.swap.host();
        host.set_hexpand(true);
        host.set_vexpand(true);
        self.swap.set_pane(&widgets.preview_ground);
        self.home.append(host);
    }

    /// The grid is to be made again: not while nobody sees it.
    pub(super) fn waits(&mut self) -> bool {
        self.behind |= self.on;
        self.on
    }

    /// The file in front is about to be another, or to look different.
    pub(super) fn hold(&self) {
        if self.on {
            self.swap.freeze();
        }
    }
}

fn sheet_key(item: &GalleryItem) -> Key {
    key_of(("file", row_key(item)))
}

impl AttachmentsGallery {
    /// The files listed are others by now.
    pub(super) fn list_keys(&mut self) {
        self.staged.keys.replace(self.all_items.iter().map(sheet_key).collect());
    }

    pub(super) fn on_staged(&mut self, on: bool, seen: bool, widgets: &AttachmentsGalleryWidgets, sender: &ComponentSender<Self>) {
        if self.staged.on == on {
            return;
        }
        if on {
            self.staged.picked = self.preview.is_some();
            let first = self.front();
            if first.is_some() {
                self.staged.left = None;
            }
            self.staged.on = true;
            if let Some(first) = first.filter(|_| self.preview.is_none()) {
                self.show_preview(first, None, sender);
            }
        } else {
            self.staged.on = false;
            if !(seen && self.staged.picked) {
                self.preview = None;
                self.preview_texture = None;
            }
            if std::mem::take(&mut self.staged.behind) {
                self.rebuild_view(sender);
            }
            self.staged.drawn.borrow_mut().clear();
        }
        self.side.view.set_visible(!on);
        let ground = &widgets.preview_ground;
        if on {
            ground.add_css_class("on-sheet");
        } else {
            ground.remove_css_class("on-sheet");
        }
        for button in [&widgets.preview_close, &widgets.preview_back, &widgets.preview_on] {
            button.set_visible(!on);
        }
    }

    pub(super) fn on_picked(&mut self, index: usize, sender: &ComponentSender<Self>) {
        self.staged.picked = true;
        if self.preview != Some(index) || self.versions.shown.is_some() {
            self.show_preview(index, None, sender);
        }
    }

    pub(super) fn on_thumbnail(&self, key: Key, under: Option<u64>) {
        self.staged.drawn.borrow_mut().insert(key, under.map_or(Drawn::Never, Drawn::Under));
    }

    /// The file on the sheet, for after the list has changed.
    pub(super) fn previewed(&self) -> Option<(RowKey, usize)> {
        let at = self.preview.filter(|_| self.staged.on)?;
        Some((row_key(self.item_at(at)?), at))
    }

    /// Keep that on the sheet, or have what took its place there.
    pub(super) fn preview_again(&mut self, was: Option<(RowKey, usize)>, sender: &ComponentSender<Self>) {
        if !self.staged.on {
            return;
        }
        let Some(last) = self.all_items.len().checked_sub(1) else {
            if let Some((key, _)) = was.filter(|(_, at)| self.staged.picked || *at > 0) {
                self.staged.left = Some(key);
            }
            self.staged.hold();
            self.preview = None;
            self.preview_texture = None;
            return;
        };
        let left = self.staged.left.take().filter(|_| was.is_none());
        self.staged.picked |= left.is_some();
        let (key, at) = was.map_or((left, 0), |(key, at)| (Some(key), at));
        let now = self.all_items.iter().position(|i| Some(row_key(i)) == key);
        match now {
            Some(now) if self.preview_texture.is_some() => self.preview = Some(now),
            _ => self.show_preview(now.unwrap_or(at).min(last), None, sender),
        }
    }

    /// The stage is to be told, if the lightbox is on it.
    pub(super) fn tell_stage(&self, sender: &ComponentSender<Self>) {
        if self.staged.on {
            let _ = sender.output(GalleryOutput::Restaged);
        }
    }

    /// The first file on screen.
    fn first_seen(&self) -> usize {
        let at = |w: Option<gtk::Widget>| {
            let w = w.filter(|w| w.is_mapped())?;
            let view = w.ancestor(gtk::ScrolledWindow::static_type())?;
            Some(w.compute_bounds(&view)?.y() >= 0.0)
        };
        let seen = |i: &usize| match self.view_table {
            true => at(self.table.row_at_index(*i as i32).and_upcast()),
            false => at(self.flow.child_at_index(*i as i32).and_upcast()),
        };
        (0..self.all_items.len()).find(|i| seen(i) == Some(true)).unwrap_or(0)
    }

    fn picture(&self, item: &GalleryItem) -> Option<gdk::Texture> {
        let key = sheet_key(item);
        let drawn = self.staged.drawn.borrow().get(&key).copied();
        let there = match drawn {
            Some(Drawn::Waits | Drawn::Never) => return None,
            Some(Drawn::Under(under)) => known_thumbnail(under),
            None => None,
        };
        if there.is_some() {
            return there;
        }
        let Some(data) = item.data.as_ref() else {
            // It was let go. The page without it is another one than that
            // with it, or nobody would ask again once the file is here: the
            // thumbnail may be back before, for another file just like it.
            self.staged.drawn.borrow_mut().remove(&key);
            return None;
        };
        let (now, picture) = match thumbnail_texture(&item.name, data) {
            Thumbnail::Ready(picture) => (Drawn::Under(thumb_cache_key(data)), Some(picture)),
            Thumbnail::Fallback => (Drawn::Never, None),
            Thumbnail::Pending => {
                let (input, under) = (self.staged.input.clone(), thumb_cache_key(data));
                spawn_thumbnail_render(&item.name, data.clone(), move |picture| {
                    let _ = input.send(GalleryInput::Thumbnail(key, picture.map(|_| under)));
                });
                (Drawn::Waits, None)
            }
        };
        self.staged.drawn.borrow_mut().insert(key, now);
        picture
    }
}

impl Shelved for AttachmentsGallery {
    fn lives(&self) -> Lives {
        let Staged { swap, home, keys, .. } = &self.staged;
        let (flow, table, keys) = (self.flow.downgrade(), self.table.downgrade(), Rc::downgrade(keys));
        Lives {
            swap: swap.clone(),
            home: home.clone(),
            most: WIDE,
            words: [i18n("Next file"), i18n("Previous file")],
            actions: i18n("Show file actions"),
            cards: true,
            beside: None,
            rows: Rc::new(move |within| {
                let (Some(flow), Some(table), Some(keys)) = (flow.upgrade(), table.upgrade(), keys.upgrade()) else {
                    return Vec::new();
                };
                let grid = flow.is_mapped();
                let list: &gtk::Widget = if grid { flow.upcast_ref() } else { table.upcast_ref() };
                let view = list.ancestor(gtk::ScrolledWindow::static_type()).filter(|v| v.is_mapped());
                let Some(view) = view.and_then(|v| v.compute_bounds(within)) else { return Vec::new() };
                let keys = keys.borrow();
                keys.iter()
                    .enumerate()
                    .filter_map(|(i, key)| {
                        let cell: gtk::Widget = match grid {
                            true => flow.child_at_index(i as i32)?.upcast(),
                            false => table.row_at_index(i as i32)?.upcast(),
                        };
                        Some((*key, cell.compute_bounds(within)?.intersection(&view)?))
                    })
                    .collect()
            }),
            cuts: vec![self.root.downgrade()],
        }
    }

    fn staged(&self, on: bool, seen: bool) {
        let _ = self.staged.input.send(GalleryInput::Staged { on, seen });
    }

    fn count(&self) -> usize {
        self.all_items.len()
    }

    fn front(&self) -> Option<usize> {
        match self.preview {
            Some(at) => Some(at).filter(|at| *at < self.all_items.len()),
            None => (!self.all_items.is_empty()).then(|| self.first_seen()),
        }
    }

    fn key_at(&self, index: usize) -> Option<Key> {
        self.staged.keys.borrow().get(index).copied()
    }

    fn mark_at(&self, index: usize) -> u64 {
        let drawn = self.key_at(index).and_then(|k| self.staged.drawn.borrow().get(&k).copied());
        let drawn = drawn.filter(|d| !matches!(d, Drawn::Waits));
        // Once there is a thumbnail the file itself can come and go.
        self.item_at(index).map_or(0, |i| mark_of((&i.name, i.size, drawn, drawn.is_none() && i.data.is_some())))
    }

    fn page_at(&self, index: usize) -> Option<Page> {
        let item = self.item_at(index)?;
        let picture = self.picture(item);
        let from = item.from_name.trim();
        Some(Page {
            subject: item.name.clone(),
            sender: if from.is_empty() { i18n("Unknown") } else { from.to_string() },
            begins: item.subject.clone(),
            account: item.human_size(),
            date: item.date_label(),
            short: item.date_label(),
            leaf: Leaf::File { picture, icon: icon_for(&item.name), tints: icon_colors(&item.name) },
            // After it was asked for its picture, which changes that.
            marks: Marks { words: self.mark_at(index), ..Marks::default() },
            ..Page::default()
        })
    }

    fn caption(&self) -> String {
        match self.front().and_then(|i| self.item_at(i)) {
            Some(item) => item.date_label(),
            None if self.awaited() => i18n("Loading attachments…"),
            None if self.query.trim().is_empty() => i18n("No attachments"),
            None => i18n("No matching attachments"),
        }
    }

    fn awaited(&self) -> bool {
        self.all_items.is_empty() && (self.loading || self.loading_more)
    }

    /// A page of a document is on its way.
    fn is_ready(&self) -> bool {
        self.shows() != "rendering"
    }

    fn want_more(&self) {
        let _ = self.staged.input.send(GalleryInput::LoadMore);
    }

    fn in_view(&self, seen: Range<usize>) {
        let _ = self.staged.input.send(GalleryInput::InView(seen));
    }

    fn actions(&self) -> Vec<ActionGroup> {
        let menu = self.front().map(|i| self.menu(i)).unwrap_or_default();
        menu.into_iter().map(|entries| ActionGroup { closes: true, entries }).collect()
    }

    fn menu(&self, index: usize) -> Vec<Vec<MenuEntry>> {
        self.file_menu(index, &self.staged.input)
    }

    fn pick(&self, index: usize) {
        let _ = self.staged.input.send(GalleryInput::Picked(index));
    }
}
