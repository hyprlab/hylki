//! Frosted glass: what lies under a plate, blurred. CSS has it as
//! `backdrop-filter`, but there the blur runs out into nothing at the
//! window's edges, where it is half see-through, with what is sharp under it.
//! Here it is made whole again.

use std::ffi::{c_void, CStr};
use std::sync::OnceLock;

use gtk::prelude::*;
use gtk::{ffi, glib::translate::ToGlibPtr, graphene, gsk};

/// GTK blurs by half of this, as a standard deviation.
const BLUR: f32 = 36.0;
/// How far around the plate what is under it is taken along, so that the
/// blur has something to run into.
const AROUND: f32 = 60.0;
/// In a corner of the window a quarter of the blur is there. Times this it is
/// whole, while nothing stays nothing.
const WHOLE: f32 = 8.0;

type PushCopy = unsafe extern "C" fn(*mut ffi::GtkSnapshot);
type AppendPaste = unsafe extern "C" fn(*mut ffi::GtkSnapshot, *const graphene::ffi::graphene_rect_t, usize);

/// Both calls, from a GTK that has them (4.22).
fn calls() -> Option<(PushCopy, AppendPaste)> {
    static CALLS: OnceLock<Option<(PushCopy, AppendPaste)>> = OnceLock::new();
    // SAFETY: this only looks a name up, in what is loaded already.
    let find = |name: &CStr| Some(unsafe { libc::dlsym(libc::RTLD_DEFAULT, name.as_ptr()) }).filter(|at| !at.is_null());
    *CALLS.get_or_init(|| {
        let (push, paste) = (find(c"gtk_snapshot_push_copy")?, find(c"gtk_snapshot_append_paste")?);
        // SAFETY: the signatures are those in gtksnapshot.h.
        Some(unsafe { (std::mem::transmute::<*mut c_void, PushCopy>(push), std::mem::transmute::<*mut c_void, AppendPaste>(paste)) })
    })
}

/// Draw `plate` as frosted glass with `over` on top of it, `there` of the way
/// to being all there. With an older GTK it is clear glass.
pub(super) fn frosted(snapshot: &gtk::Snapshot, plate: &gsk::RoundedRect, there: f64, over: impl FnOnce()) {
    let calls = calls();
    let to: *mut ffi::GtkSnapshot = snapshot.to_glib_none().0;
    if let Some((push_copy, _)) = calls {
        // SAFETY: a live snapshot. Popped below.
        unsafe { push_copy(to) };
    }
    snapshot.push_opacity(there);
    if let Some((_, append_paste)) = calls {
        let around = plate.bounds().inset_r(-AROUND, -AROUND);
        let rows = [1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, WHOLE];
        snapshot.push_rounded_clip(plate);
        snapshot.push_color_matrix(&graphene::Matrix::from_float(rows), &graphene::Vec4::zero());
        snapshot.push_blur(f64::from(BLUR));
        // SAFETY: a live snapshot with a copy pushed, and a rectangle that
        // outlives the call.
        unsafe { append_paste(to, around.to_glib_none().0, 0) };
        snapshot.pop();
        snapshot.pop();
        snapshot.pop();
    }
    over();
    snapshot.pop();
    if calls.is_some() {
        snapshot.pop();
    }
}
