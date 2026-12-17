//! Letting go of the emoji choosers, and of what drawing them left behind,
//! once nobody has chosen an emoji for a while.
//!
//! A chooser makes a label for every emoji there is. With a color emoji font
//! drawn as vectors (Fedora's Noto Color Emoji is COLRv1), cairo keeps every
//! glyph it has measured or drawn as a recording, once per font size: about
//! 190 MB for a chooser that was only built and nearly 600 MB for one that
//! was shown. None of it goes with the chooser. Pango keeps the fonts in its
//! cache, and cairo keeps the last few hundred fonts nobody uses any more,
//! glyphs and all, in case one is asked for again.
//!
//! So five minutes after the last chooser closed, or ten seconds after the
//! user left a page that offered one ([`soon`]), every chooser not on
//! screen is taken off its owner, Pango's font cache is cleared so nothing
//! refers to the emoji fonts any more, and enough throwaway fonts pass
//! through cairo's list of unused ones to push the emoji fonts off it. The
//! next chooser is built afresh, as the first one was.

use std::cell::RefCell;
use std::time::Duration;

use gtk::glib;
use gtk::glib::translate::{IntoGlib, ToGlibPtr};
use gtk::prelude::*;

/// How long after the last chooser closed its memory is let go of.
const UNUSED_FOR: Duration = Duration::from_secs(5 * 60);

/// cairo keeps this many fonts nobody uses any more
/// (CAIRO_SCALED_FONT_MAX_HOLDOVERS is 256); making and dropping more than
/// that pushes the ones before them off the list, and they are freed.
const PUSH_THROUGH: usize = 300;

/// Marks a menu button whose chooser [`super::lazy_button`] makes again when
/// it is next opened, so taking it away leaves the button working.
pub(super) const LAZY: &str = "hylki-emoji-lazy";

/// How long after the user is done with an editor that offered a chooser
/// ([`soon`]) its memory is let go of: long enough for a page that comes
/// straight back, not so long that it lingers.
const DONE_FOR: Duration = Duration::from_secs(10);

thread_local! {
    static TIMER: RefCell<Option<glib::SourceId>> = const { RefCell::new(None) };
    /// Whether a chooser has been made since memory was last let go of:
    /// with none, there is nothing to let go of.
    static MADE: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

/// Note that a chooser was made.
pub(super) fn made() {
    MADE.with(|m| m.set(true));
}

/// The user is done with the place that offered a chooser: let go of it
/// and its glyphs shortly, rather than after the usual wait, if one was
/// made at all.
pub(super) fn soon() {
    if MADE.with(std::cell::Cell::get) {
        schedule_in(DONE_FOR.min(unused_for()));
    }
}

/// Start the timer whenever any chooser closes, in any window, whoever made
/// it: GTK's own in text views included.
pub(super) fn install() {
    let popover = gtk::Popover::static_type().into_glib();
    // SAFETY: plain GObject calls on a registered type. The class is held
    // for the process, so the "closed" signal it defines exists to look up;
    // the hook takes no data, so there is nothing to free.
    unsafe {
        glib::gobject_ffi::g_type_class_ref(popover);
        let id = glib::gobject_ffi::g_signal_lookup(c"closed".as_ptr(), popover);
        if id == 0 {
            return;
        }
        glib::gobject_ffi::g_signal_add_emission_hook(
            id,
            0,
            Some(on_popover_closed),
            std::ptr::null_mut(),
            None,
        );
    }
}

unsafe extern "C" fn on_popover_closed(
    _hint: *mut glib::gobject_ffi::GSignalInvocationHint,
    n_params: u32,
    params: *const glib::gobject_ffi::GValue,
    _data: glib::ffi::gpointer,
) -> glib::ffi::gboolean {
    if n_params > 0 {
        // SAFETY: the first parameter of a signal is the instance emitting
        // it, a GtkPopover here.
        let is_chooser = unsafe {
            let instance = glib::gobject_ffi::g_value_peek_pointer(params)
                as *mut glib::gobject_ffi::GTypeInstance;
            glib::gobject_ffi::g_type_check_instance_is_a(
                instance,
                gtk::EmojiChooser::static_type().into_glib(),
            ) != 0
        };
        if is_chooser {
            schedule();
        }
    }
    glib::ffi::GTRUE
}

fn unused_for() -> Duration {
    // A shorter wait for the memory probe (HYLKI_SHOWCASE_EMOJI).
    std::env::var("HYLKI_SHOWCASE_EMOJI_RELEASE")
        .ok()
        .and_then(|v| v.parse().ok())
        .map(Duration::from_secs)
        .unwrap_or(UNUSED_FOR)
}

/// (Re)start the wait from now.
pub(super) fn schedule() {
    schedule_in(unused_for());
}

fn schedule_in(wait: Duration) {
    TIMER.with(|t| {
        if let Some(id) = t.borrow_mut().take() {
            id.remove();
        }
        let id = glib::timeout_add_local_once(wait, || {
            TIMER.with(|t| t.borrow_mut().take());
            release();
        });
        *t.borrow_mut() = Some(id);
    });
}

/// How often a step waiting for a quiet moment looks again, and how many
/// times before it goes ahead regardless: a spinner that never stops must
/// not keep the memory forever.
const QUIET_POLL: Duration = Duration::from_secs(2);
const QUIET_TRIES: u32 = 30;

fn release() {
    when_quiet(|| {
        let started = std::time::Instant::now();
        let mut choosers = Vec::new();
        let windows = gtk::Window::toplevels();
        for i in 0..windows.n_items() {
            if let Some(w) = windows.item(i).and_downcast::<gtk::Widget>() {
                collect(&w, &mut choosers);
            }
        }
        if choosers.iter().any(|c| c.is_mapped()) {
            schedule();
            return;
        }
        let taken = choosers.iter().filter(|c| take_away(c)).count();
        MADE.with(|m| m.set(false));
        let kept = choosers.len() - taken;
        drop(choosers);
        let detached = started.elapsed();
        // The fonts once the choosers taken away are gone, the trim once
        // the fonts are: each a few tens of milliseconds, so each in a
        // quiet moment of its own.
        when_quiet(move || {
            let started = std::time::Instant::now();
            forget_fonts();
            let fonts = started.elapsed();
            when_quiet(move || {
                let started = std::time::Instant::now();
                let trimmed = crate::desktop::memory_report::trim_if_worthwhile();
                tracing::info!(
                    taken,
                    kept,
                    trimmed_mb = trimmed.map(|b| b / (1024 * 1024)),
                    "emoji: let go of the choosers and their glyphs \
                     (choosers {detached:?}, fonts {fonts:?}, trim {:?})",
                    started.elapsed()
                );
            });
        });
    });
}

/// Run `step` in a quiet moment: when nothing has been drawn for a second,
/// so no list is scrolling, nothing is animating and most likely nobody is
/// typing or pointing, and then only once nothing else is waiting on the
/// main loop. A step that held up a frame would show as a stutter.
fn when_quiet(step: impl FnOnce() + 'static) {
    fn attempt(step: Box<dyn FnOnce()>, tries: u32) {
        if tries < QUIET_TRIES && !quiet() {
            glib::timeout_add_local_once(QUIET_POLL, move || attempt(step, tries + 1));
            return;
        }
        let mut step = Some(step);
        glib::idle_add_local_full(glib::Priority::LOW, move || {
            if let Some(step) = step.take() {
                step();
            }
            glib::ControlFlow::Break
        });
    }
    attempt(Box::new(step), 0);
}

thread_local! {
    /// When any window last drew a frame, in glib's monotonic microseconds.
    static LAST_FRAME: std::cell::Cell<i64> = const { std::cell::Cell::new(0) };
}

/// Whether no window has drawn a frame for a second. Every window's frame
/// clock notes its frames from the first time this is asked; one not yet
/// noted counts as having just drawn, so the first answer is no.
fn quiet() -> bool {
    let now = glib::monotonic_time();
    let windows = gtk::Window::toplevels();
    for i in 0..windows.n_items() {
        let Some(clock) = windows
            .item(i)
            .and_downcast::<gtk::Widget>()
            .and_then(|w| w.frame_clock())
        else {
            continue;
        };
        // SAFETY: a bool flag under a key only this module uses.
        let noted = unsafe { clock.data::<bool>("hylki-frame-noted").is_some() };
        if !noted {
            unsafe { clock.set_data("hylki-frame-noted", true) };
            clock.connect_after_paint(|_| LAST_FRAME.with(|t| t.set(glib::monotonic_time())));
            LAST_FRAME.with(|t| t.set(now));
        }
    }
    let ago = now - LAST_FRAME.with(|t| t.get());
    ago > 1_000_000
}

/// Every chooser under `widget`, popovers included: they are children of
/// the widget they point at.
fn collect(widget: &gtk::Widget, out: &mut Vec<gtk::EmojiChooser>) {
    if let Some(chooser) = widget.downcast_ref::<gtk::EmojiChooser>() {
        out.push(chooser.clone());
        return;
    }
    let mut child = widget.first_child();
    while let Some(c) = child {
        collect(&c, out);
        child = c.next_sibling();
    }
}

/// Take `chooser` off its owner the way the owner expects, so that the
/// owner makes another when next asked. A chooser held any other way is
/// left alone: taking it would leave its owner pointing at nothing.
fn take_away(chooser: &gtk::EmojiChooser) -> bool {
    let Some(parent) = chooser.parent() else {
        return false;
    };
    if let Some(button) = parent.downcast_ref::<gtk::MenuButton>() {
        let lazy = unsafe { button.data::<bool>(LAZY).is_some() };
        if lazy && button.popover().as_ref() == Some(chooser.upcast_ref()) {
            button.set_popover(gtk::Widget::NONE);
            return true;
        }
        return false;
    }
    // A text field or text view keeps its chooser under GTK's key, with no
    // reference of its own, and unparents it when it goes: the key is
    // cleared first so that it does not unparent it a second time.
    if (parent.is::<gtk::Text>() || parent.is::<gtk::TextView>())
        && super::stored(&parent).as_ref() == Some(chooser)
    {
        let obj: *mut glib::gobject_ffi::GObject =
            parent.upcast_ref::<glib::Object>().to_glib_none().0;
        // SAFETY: clears a data pointer GTK reads with g_object_get_data.
        unsafe {
            glib::gobject_ffi::g_object_set_data(obj, super::KEY.as_ptr(), std::ptr::null_mut())
        };
        chooser.unparent();
        return true;
    }
    false
}

/// Drop Pango's cached fonts, then push the emoji fonts off cairo's list
/// of unused ones. Text on screen keeps the fonts it is laid out with, and
/// new text gets the same faces back, so nothing changes on screen.
fn forget_fonts() {
    clear_pango_cache();
    use gtk::cairo;
    let Ok(face) = cairo::FontFace::toy_create(
        "sans-serif",
        cairo::FontSlant::Normal,
        cairo::FontWeight::Normal,
    ) else {
        return;
    };
    let Ok(options) = cairo::FontOptions::new() else {
        return;
    };
    let ctm = cairo::Matrix::identity();
    for i in 0..PUSH_THROUGH {
        // A different size each time: cairo hands back the same font for
        // the same size, which would not push anything off.
        let size = 1.0 + i as f64 / 64.0;
        let matrix = cairo::Matrix::new(size, 0.0, 0.0, size, 0.0, 0.0);
        let _ = cairo::ScaledFont::new(&face, &matrix, &ctm, &options);
    }
}

/// `pango_fc_font_map_cache_clear` on the font map GTK draws with. It lives
/// in libpangoft2, which GTK has loaded but the app does not link, so it is
/// looked up rather than declared.
fn clear_pango_cache() {
    extern "C" {
        fn dlsym(
            handle: *mut std::ffi::c_void,
            name: *const std::ffi::c_char,
        ) -> *mut std::ffi::c_void;
    }
    type GetType = unsafe extern "C" fn() -> glib::ffi::GType;
    type CacheClear = unsafe extern "C" fn(*mut gtk::pango::ffi::PangoFontMap);
    // SAFETY: dlsym with RTLD_DEFAULT (null) only looks a name up; each
    // pointer found is called with the signature pango.h gives it, and only
    // on a font map that is a PangoFcFontMap.
    unsafe {
        let get_type = dlsym(std::ptr::null_mut(), c"pango_fc_font_map_get_type".as_ptr());
        let clear = dlsym(
            std::ptr::null_mut(),
            c"pango_fc_font_map_cache_clear".as_ptr(),
        );
        if get_type.is_null() || clear.is_null() {
            return;
        }
        let get_type: GetType = std::mem::transmute(get_type);
        let clear: CacheClear = std::mem::transmute(clear);
        let map = pangocairo::FontMap::default();
        let ptr: *mut gtk::pango::ffi::PangoFontMap = map.to_glib_none().0;
        if glib::gobject_ffi::g_type_check_instance_is_a(ptr as *mut _, get_type()) != 0 {
            clear(ptr);
        }
    }
}
