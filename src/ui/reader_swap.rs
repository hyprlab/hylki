//! Opening a message as one change on screen: the reading pane is frozen
//! (a still of it laid over it), everything under the still changes as it
//! arrives, and the still is lifted in one frame once the new message is
//! ready to look at.
//!
//! Opening a message changes many things that arrive one by one: the
//! subject, the banners, the attachment drawer and its room, the document
//! and where it is scrolled to. Applied as they came, each showed on its
//! own: a subject over the last message's body, a drawer that went and
//! came back, a page that showed and then jumped. Under the still they
//! settle unseen, at the pane's final size, and the reader cuts from one
//! message to the next, the way a browser holds a page until the next one
//! can paint.
//!
//! The still is taken at once, from what GTK draws for the pane (the page
//! included: the WebView draws its last frame), and rendered to a texture
//! there and then, so nothing that changes afterwards can show in it. An
//! asynchronous snapshot from WebKit came too late on real hardware, where
//! the app is busy right after a click, and the pane went uncovered.

use adw::prelude::*;
use relm4::prelude::*;
use std::cell::{Cell, RefCell};
use std::rc::Rc;

/// A freeze nothing lifts (a page that never reports in) ends on its own.
const BACKSTOP_MS: u64 = 1500;
const BACKSTOP: &str = "backstop";

/// Told that a freeze has ended, whether the pane said so itself, and whether
/// it is one `begin` began.
type Revealed = Box<dyn Fn(bool, bool)>;

struct Inner {
    /// Holds the pane, with the still laid over it.
    host: gtk::Overlay,
    still: gtk::Picture,
    frozen: Cell<bool>,
    /// Bumped per freeze, so what was meant to end one (a reveal, the
    /// backstop) can't end the next.
    generation: Cell<u64>,
    revealed: RefCell<Option<Revealed>>,
    /// The freeze begun by `begin`, until it ends.
    begun: Cell<Option<u64>>,
}

/// One reading pane's freeze. Cheap to clone; the reader, its attachment
/// drawer and their owner share it.
#[derive(Clone)]
pub(crate) struct ReaderSwap(Rc<Inner>);

impl ReaderSwap {
    pub(crate) fn new() -> Self {
        let still = gtk::Picture::new();
        // The pane keeps its size while frozen (the window does), so the
        // still lies exactly over it.
        still.set_content_fit(gtk::ContentFit::Fill);
        still.set_can_shrink(true);
        still.set_can_target(false);
        still.set_can_focus(false);
        still.set_visible(false);
        // Opaque: where the pane draws no ground of its own (around the
        // subject), what changes under the still must not show through.
        still.add_css_class("reader-swap-still");
        let host = gtk::Overlay::new();
        host.add_overlay(&still);
        Self(Rc::new(Inner {
            host,
            still,
            frozen: Cell::new(false),
            generation: Cell::new(0),
            revealed: RefCell::default(),
            begun: Cell::default(),
        }))
    }

    /// The widget that holds the pane: placed where the pane would be.
    pub(crate) fn host(&self) -> &gtk::Overlay {
        &self.0.host
    }

    /// The pane that is frozen: the reader with its attachment drawer.
    pub(crate) fn set_pane(&self, pane: &impl IsA<gtk::Widget>) {
        self.0.host.set_child(Some(pane));
    }

    pub(crate) fn generation(&self) -> u64 {
        self.0.generation.get()
    }

    /// The pane is held: what changes on it is not seen.
    pub(crate) fn held(&self) -> bool {
        self.0.frozen.get()
    }

    /// The still is up over the pane. A freeze can be held without one (the
    /// pane was not on screen, or GTK drew nothing for it), and then what
    /// changes on the pane shows.
    pub(crate) fn covered(&self) -> bool {
        let inner = &self.0;
        inner.frozen.get() && inner.still.is_visible()
    }

    /// What the pane shows, as a picture: the still while one is up.
    pub(crate) fn picture(&self) -> Option<gtk::gdk::Texture> {
        let inner = &self.0;
        if self.covered() {
            return inner.still.paintable().and_downcast();
        }
        let pane = inner.host.child().filter(|p| p.is_mapped())?;
        still_of(&inner.host, &pane).ok()
    }

    /// Hold what the pane shows now until `reveal`. A freeze already under
    /// way carries on: the still up is what the reader last saw.
    pub(crate) fn freeze(&self) {
        let inner = &self.0;
        let Some(generation) = self.hold(BACKSTOP_MS) else { return };
        let Some(pane) = inner.host.child().filter(|p| p.is_mapped()) else {
            // Nothing on screen: nothing to hold.
            tracing::debug!(target: "hylki::swap", "freeze {generation}: pane not on screen");
            return;
        };
        let started = std::time::Instant::now();
        match still_of(&inner.host, &pane) {
            Ok(still) => {
                inner.still.set_paintable(Some(&still));
                inner.still.set_visible(true);
                tracing::debug!(
                    target: "hylki::swap",
                    "freeze {generation}: still up in {:?}",
                    started.elapsed()
                );
            }
            // The pane changes in view, as it did before the freeze.
            Err(why) => {
                tracing::debug!(target: "hylki::swap", "freeze {generation}: no still: {why}")
            }
        }
    }

    /// A freeze with no still, for a pane that is not to be seen anyway: it
    /// only waits for the pane to be ready. One under way for another reason, such as a page drawn anew in
    /// other colors, can no longer end: its end would be taken for this one's.
    pub(crate) fn begin(&self, at_most_ms: u64) {
        self.0.frozen.set(false);
        self.0.begun.set(self.hold(at_most_ms));
    }

    /// `None` with one under way.
    fn hold(&self, at_most_ms: u64) -> Option<u64> {
        let inner = &self.0;
        if inner.frozen.replace(true) {
            return None;
        }
        let generation = inner.generation.get().wrapping_add(1);
        inner.generation.set(generation);
        let backstop = self.clone();
        gtk::glib::timeout_add_local_once(std::time::Duration::from_millis(at_most_ms), move || {
            backstop.reveal(generation, BACKSTOP)
        });
        Some(generation)
    }

    /// Call `then` whenever a freeze ends, with whether the pane was ready
    /// or only had no more time, and whether `begin` began it.
    pub(crate) fn connect_revealed(&self, then: impl Fn(bool, bool) + 'static) {
        self.0.revealed.replace(Some(Box::new(then)));
    }

    /// Show the pane as it now is, in one frame: the reader cuts from one
    /// message to the next. Only for the freeze it was meant for: a later
    /// one has a still of its own. `why` is for the log.
    pub(crate) fn reveal(&self, generation: u64, why: &str) {
        let inner = &self.0;
        if inner.generation.get() != generation || !inner.frozen.get() {
            return;
        }
        tracing::debug!(target: "hylki::swap", "reveal {generation}: {why}");
        inner.frozen.set(false);
        inner.still.set_visible(false);
        inner.still.set_paintable(None::<&gtk::gdk::Paintable>);
        let begun = inner.begun.take() == Some(generation);
        if let Some(then) = inner.revealed.borrow().as_ref() {
            then(why != BACKSTOP, begun);
        }
    }
}

/// What `pane` shows in `host` now, as a texture: drawn the way the host
/// draws it and rendered at once, at the screen's scale. `Err` says why
/// there is none, for the log.
/// What `pane` shows, which fills `host`, as a picture.
pub(crate) fn still_of(host: &impl IsA<gtk::Widget>, pane: &gtk::Widget) -> Result<gtk::gdk::Texture, String> {
    let all = gtk::graphene::Rect::new(0.0, 0.0, host.width() as f32, host.height() as f32);
    still_of_part(host, pane, &all)
}

/// The same of a part of `host`.
pub(crate) fn still_of_part(
    host: &impl IsA<gtk::Widget>,
    pane: &gtk::Widget,
    part: &gtk::graphene::Rect,
) -> Result<gtk::gdk::Texture, String> {
    let native = host.native().ok_or("no native")?;
    let renderer = native.renderer().ok_or("no renderer")?;
    let scale = native.surface().map(|s| s.scale()).unwrap_or(1.0) as f32;
    if part.width() <= 0.0 || part.height() <= 0.0 {
        return Err(format!("{}x{} to show", part.width(), part.height()));
    }
    // GTK lays widgets out at the next frame and will not draw one that is
    // waiting for it ("snapshot without a current allocation"): something
    // in the pane often has, just before a click. Lay it out now, at the
    // size it has (the host gives it all its room), as that frame would. Its
    // own width and height are without its padding.
    let whole = pane.compute_bounds(pane).unwrap_or(*part);
    pane.allocate(whole.width() as i32, whole.height() as i32, -1, None);
    let snapshot = gtk::Snapshot::new();
    snapshot.scale(scale, scale);
    host.snapshot_child(pane, &snapshot);
    let node = snapshot.to_node().ok_or_else(|| {
        format!(
            "the pane drew nothing (mapped {}, drawable {}, {}x{}, opacity {})",
            pane.is_mapped(),
            pane.is_drawable(),
            pane.width(),
            pane.height(),
            pane.opacity()
        )
    })?;
    let viewport = part.scale(scale, scale);
    Ok(renderer.render_texture(&node, Some(&viewport)))
}
