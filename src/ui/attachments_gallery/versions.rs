//! The versions of a file in a conversation (#841): the switch that groups
//! them, the lists the cache answers with, and what the grid and the table
//! show of them.

use std::collections::{HashMap, HashSet};

use adw::prelude::*;
use relm4::ComponentSender;

use crate::models::GalleryItem;

use super::labels::versions_text;
use super::msg::row_key;
use super::{build_row, key_of, AttachmentsGallery, GalleryOutput, GalleryRequest};

/// What the gallery knows of its files' versions.
pub(super) struct Versions {
    /// Each file shows once, as its newest version (persisted).
    pub(super) grouped: bool,
    /// The versions asked for so far, oldest first, by `version_key`.
    pub(super) lists: HashMap<String, Vec<GalleryItem>>,
    /// The table's rows with their versions folded out.
    open: HashSet<String>,
    /// The version the lightbox shows; the newest when `None`.
    pub(super) shown: Option<usize>,
}

impl Versions {
    pub(super) fn load() -> Versions {
        Versions {
            grouped: crate::config::load_gallery_group_versions(),
            lists: HashMap::new(),
            open: HashSet::new(),
            shown: None,
        }
    }
}

impl AttachmentsGallery {
    pub(super) fn on_set_group_versions(&mut self, on: bool, sender: &ComponentSender<Self>) {
        if self.versions.grouped != on {
            self.versions.grouped = on;
            crate::config::save_gallery_group_versions(on);
            self.reload(sender);
        }
    }

    pub(super) fn request_versions(&self, key: &str, sender: &ComponentSender<Self>) {
        let _ = sender.output(GalleryOutput::Load(GalleryRequest {
            versions_of: Some(key.to_string()),
            ..self.request(0)
        }));
    }

    /// A first page replaced the list: forget the versions of files no
    /// longer on it, and ask again for those folded out.
    pub(super) fn renew_versions(&mut self, sender: &ComponentSender<Self>) {
        let listed: HashSet<&str> = self
            .all_items
            .iter()
            .map(|i| i.version_key.as_str())
            .collect();
        self.versions.open.retain(|k| listed.contains(k.as_str()));
        let open = &self.versions.open;
        self.versions.lists.retain(|k, _| open.contains(k));
        for key in open {
            self.request_versions(key, sender);
        }
    }

    /// The cache answered with a file's versions. Its row follows them: one
    /// may have been deleted or have come in since the page was read.
    pub(super) fn on_versions(
        &mut self,
        key: String,
        items: Vec<GalleryItem>,
        sender: &ComponentSender<Self>,
    ) {
        let Some(at) = self.all_items.iter().position(|i| i.version_key == key) else {
            return;
        };
        let was = self.previewed();
        let Some(newest) = items.last() else {
            self.all_items.remove(at);
            self.total = self.total.saturating_sub(1);
            self.preview = None;
            self.rebuild_view(sender);
            self.preview_again(was, sender);
            return;
        };
        let row = &self.all_items[at];
        let changed = row_key(row) != row_key(newest) || row.versions as usize != items.len();
        if changed {
            let several = items.len() > 1;
            self.all_items[at] = GalleryItem {
                versions: items.len() as u32,
                version_key: if several { key.clone() } else { String::new() },
                ..newest.clone()
            };
        }
        self.versions.shown = self.versions.shown.filter(|v| *v < items.len());
        let open = self.versions.open.contains(&key);
        self.versions.lists.insert(key, items);
        if changed {
            self.rebuild_view(sender);
        } else if open {
            self.rebuild_row(at, sender);
        }
        if self.preview == Some(at) {
            self.refresh_preview(sender);
        }
    }

    pub(super) fn on_toggle_versions(&mut self, index: usize, sender: &ComponentSender<Self>) {
        let Some(key) = self.item_at(index).map(|i| i.version_key.clone()) else {
            return;
        };
        if self.versions.open.remove(&key) {
            self.rebuild_row(index, sender);
            return;
        }
        let known = self.versions.lists.contains_key(&key);
        self.versions.open.insert(key.clone());
        if known {
            self.rebuild_row(index, sender);
        } else {
            self.request_versions(&key, sender);
        }
    }

    /// The versions to list beneath a file's row, when it is folded out.
    pub(super) fn unfolded(&self, item: &GalleryItem) -> Option<&[GalleryItem]> {
        self.versions
            .open
            .contains(&item.version_key)
            .then(|| self.versions.lists.get(&item.version_key))
            .flatten()
            .map(Vec::as_slice)
    }

    /// Draw one row of the table again, the rest and the scroll untouched.
    pub(super) fn rebuild_row(&self, index: usize, sender: &ComponentSender<Self>) {
        if !self.view_table {
            return;
        }
        let (Some(item), Some(old)) = (self.item_at(index), self.table.row_at_index(index as i32))
        else {
            return;
        };
        let focused = old.focus_child().is_some();
        let deleting = self.deleting.contains(&key_of(item));
        let versions = self.unfolded(item);
        let row = build_row(index, item, deleting, self.phone, versions, sender);
        self.table.insert(&row, index as i32);
        if focused {
            row.grab_focus();
        }
        self.table.remove(&old);
    }

    /// Open the lightbox on item `index`, at one of its versions or the
    /// newest.
    pub(super) fn show_preview(
        &mut self,
        index: usize,
        version: Option<usize>,
        sender: &ComponentSender<Self>,
    ) {
        let Some(item) = self.item_at(index) else {
            return;
        };
        if item.versions > 1 && !self.versions.lists.contains_key(&item.version_key) {
            self.request_versions(&item.version_key, sender);
        }
        self.staged.hold();
        self.preview = Some(index);
        self.versions.shown = version;
        self.refresh_preview(sender);
    }

    /// The versions of the file in the lightbox and the place of the one it
    /// shows; `None` for a file with only one, or until the cache answers.
    pub(super) fn previewed_versions(&self) -> Option<(&[GalleryItem], usize)> {
        let item = self.item_at(self.preview?)?;
        let list = self.versions.lists.get(&item.version_key)?;
        let newest = list.len().checked_sub(1)?;
        Some((list, self.versions.shown.unwrap_or(newest).min(newest)))
    }

    /// What the lightbox shows.
    pub(super) fn current(&self) -> Option<&GalleryItem> {
        match self.previewed_versions() {
            Some((list, at)) => list.get(at),
            None => self.preview.and_then(|i| self.item_at(i)),
        }
    }

    pub(super) fn step_version(&mut self, delta: i32, sender: &ComponentSender<Self>) {
        if let Some((_, at)) = self.previewed_versions() {
            if let Some(to) = at.checked_add_signed(delta as isize) {
                self.pick_version(to, sender);
            }
        }
    }

    pub(super) fn pick_version(&mut self, to: usize, sender: &ComponentSender<Self>) {
        let there = self
            .previewed_versions()
            .is_some_and(|(list, at)| to != at && to < list.len());
        if there {
            self.staged.hold();
            self.versions.shown = Some(to);
            self.refresh_preview(sender);
        }
    }

    pub(super) fn open_current(&self, sender: &ComponentSender<Self>) {
        if let Some(item) = self.current() {
            self.open(item, sender);
        }
    }

    pub(super) fn goto_current(&mut self, sender: &ComponentSender<Self>) {
        if let Some(item) = self.current() {
            self.goto(item, sender);
            self.preview = None;
        }
    }

    /// Bring the lightbox's version controls up to date.
    pub(super) fn sync_version_bar(&self) {
        self.version_bar.show(self.previewed_versions());
    }
}

/// "3 versions" on a thumbnail.
pub(super) fn badge(versions: u32) -> gtk::Label {
    let l = gtk::Label::new(Some(&versions_text(versions)));
    l.add_css_class("gallery-versions");
    l.add_css_class("osd");
    l.add_css_class("caption");
    l.set_ellipsize(gtk::pango::EllipsizeMode::End);
    l.set_can_target(false);
    l
}
