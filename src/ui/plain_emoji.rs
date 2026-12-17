//! Emoji drawn in one color, like a symbolic icon (#821): a smart folder's
//! emoji can be shown plain, in the text color of wherever it sits, rather
//! than in full color.
//!
//! The glyphs come from Noto Emoji, the outline companion of Noto Color
//! Emoji, which Hylki carries (`data/fonts`, SIL Open Font License) since
//! few systems and no Flatpak runtime have it. It costs nothing until a
//! plain emoji is first drawn or offered: only then is the font written
//! out to the cache folder and handed to Pango, which opens it as any other
//! font, and lets go of it with the rest of its fonts when the emoji chooser
//! is let go of ([`super::emoji`]).
//!
//! Pango draws an emoji from a color font whenever it can, whatever font
//! was asked for, so the layout turns font fallback off: the glyph comes
//! from Noto Emoji or not at all, and an emoji the font lacks is reported
//! as such ([`covers`]) instead of quietly drawn in color.

use std::cell::{Cell, RefCell};

use gtk::{gdk, glib, graphene, pango, prelude::*, subclass::prelude::*};

/// The font, built into the binary: its pages are only read when it is
/// first written out.
const FONT: &[u8] = include_bytes!("../../data/fonts/NotoEmoji-Regular.ttf");
const FILE_NAME: &str = "NotoEmoji-Regular.ttf";
const FAMILY: &str = "Noto Emoji";

/// Emoji presentation (VS16): Noto Emoji has no glyph for it, and with
/// fallback off it would draw as a missing-glyph box.
const VS16: char = '\u{FE0F}';

thread_local! {
    /// Whether the font is in Pango's hands: unknown until first needed.
    static READY: Cell<Option<bool>> = const { Cell::new(None) };
    /// A label to borrow the display's Pango context from, never shown.
    static FONT_SOURCE: gtk::Label = gtk::Label::new(None);
}

/// Make the font known to Pango, once. False when it cannot be, and plain
/// emoji then fall back to color.
fn ensure_font() -> bool {
    if let Some(ready) = READY.with(Cell::get) {
        return ready;
    }
    let ready = match write_font() {
        Ok(path) => add_font_file(&path),
        Err(e) => {
            tracing::warn!("plain emoji: could not write the font: {e}");
            false
        }
    };
    READY.with(|r| r.set(Some(ready)));
    ready
}

/// The font's file in the cache folder, written there if it is not there
/// already as this build has it.
fn write_font() -> std::io::Result<std::path::PathBuf> {
    let dir = glib::user_cache_dir().join("hylki").join("fonts");
    let path = dir.join(FILE_NAME);
    let same = std::fs::metadata(&path).is_ok_and(|m| m.len() == FONT.len() as u64);
    if !same {
        std::fs::create_dir_all(&dir)?;
        let tmp = dir.join(format!("{FILE_NAME}.part"));
        std::fs::write(&tmp, FONT)?;
        std::fs::rename(&tmp, &path)?;
    }
    Ok(path)
}

/// Hand the font file to the font map GTK draws with:
/// `pango_font_map_add_font_file` where Pango has it (1.56), otherwise
/// fontconfig's own list of the application's fonts, which Pango is then
/// told has changed. Both are looked up rather than linked, as GTK has
/// loaded them but the app does not link them.
fn add_font_file(path: &std::path::Path) -> bool {
    use glib::translate::ToGlibPtr;
    extern "C" {
        fn dlsym(
            handle: *mut std::ffi::c_void,
            name: *const std::ffi::c_char,
        ) -> *mut std::ffi::c_void;
    }
    type AddFontFile = unsafe extern "C" fn(
        *mut pango::ffi::PangoFontMap,
        *const std::ffi::c_char,
        *mut *mut glib::ffi::GError,
    ) -> glib::ffi::gboolean;
    type FcAppFontAddFile =
        unsafe extern "C" fn(*mut std::ffi::c_void, *const std::ffi::c_char) -> std::ffi::c_int;
    type ConfigChanged = unsafe extern "C" fn(*mut pango::ffi::PangoFontMap);

    let Ok(c_path) = std::ffi::CString::new(path.as_os_str().as_encoded_bytes()) else {
        return false;
    };
    let map = pangocairo::FontMap::default();
    let map_ptr: *mut pango::ffi::PangoFontMap = map.to_glib_none().0;
    // SAFETY: dlsym with RTLD_DEFAULT (null) only looks a name up; each
    // pointer found is called with the signature its header gives it, on
    // the font map GTK draws with and a path that outlives the call.
    unsafe {
        let add = dlsym(
            std::ptr::null_mut(),
            c"pango_font_map_add_font_file".as_ptr(),
        );
        if !add.is_null() {
            let add: AddFontFile = std::mem::transmute(add);
            let mut error = std::ptr::null_mut();
            if add(map_ptr, c_path.as_ptr(), &mut error) != 0 {
                return true;
            }
            if !error.is_null() {
                let e: glib::Error = glib::translate::from_glib_full(error);
                tracing::warn!("plain emoji: Pango refused the font: {e}");
            }
            return false;
        }
        let fc_add = dlsym(std::ptr::null_mut(), c"FcConfigAppFontAddFile".as_ptr());
        let changed = dlsym(
            std::ptr::null_mut(),
            c"pango_fc_font_map_config_changed".as_ptr(),
        );
        if fc_add.is_null() || changed.is_null() {
            return false;
        }
        let fc_add: FcAppFontAddFile = std::mem::transmute(fc_add);
        let changed: ConfigChanged = std::mem::transmute(changed);
        if fc_add(std::ptr::null_mut(), c_path.as_ptr()) == 0 {
            return false;
        }
        changed(map_ptr);
        true
    }
}

/// `emoji` laid out in Noto Emoji alone, at `px` pixels.
fn layout(emoji: &str, px: f64) -> pango::Layout {
    let text: String = emoji.chars().filter(|c| *c != VS16).collect();
    let layout = FONT_SOURCE.with(|l| l.create_pango_layout(Some(&text)));
    let mut desc = pango::FontDescription::new();
    desc.set_family(FAMILY);
    desc.set_absolute_size(px * f64::from(pango::SCALE));
    layout.set_font_description(Some(&desc));
    let attrs = pango::AttrList::new();
    attrs.insert(pango::AttrInt::new_fallback(false));
    layout.set_attributes(Some(&attrs));
    layout
}

/// Whether Noto Emoji draws `emoji` as one glyph of its own. Not when it
/// has no glyph for it, nor when it would draw a sequence it has no single
/// glyph for (a family joined by zero-width joiners) as its parts.
pub(crate) fn covers(emoji: &str) -> bool {
    if emoji.is_empty() || !ensure_font() {
        return false;
    }
    let layout = layout(emoji, 16.0);
    if layout.unknown_glyphs_count() > 0 {
        return false;
    }
    let mut glyphs = 0;
    let mut iter = layout.iter();
    loop {
        if let Some(run) = iter.run_readonly() {
            glyphs += run
                .glyph_string()
                .glyph_info()
                .iter()
                .filter(|g| g.glyph() != pango::GLYPH_EMPTY)
                .count();
        }
        if !iter.next_run() {
            break;
        }
    }
    glyphs == 1
}

mod imp {
    use super::*;

    #[derive(Default)]
    pub(crate) struct PlainEmoji {
        pub(super) text: RefCell<String>,
    }

    #[glib::object_subclass]
    impl ObjectSubclass for PlainEmoji {
        const NAME: &'static str = "HylkiPlainEmoji";
        type Type = super::PlainEmoji;
        type Interfaces = (gdk::Paintable, gtk::SymbolicPaintable);
    }

    impl ObjectImpl for PlainEmoji {}

    impl PaintableImpl for PlainEmoji {
        fn flags(&self) -> gdk::PaintableFlags {
            gdk::PaintableFlags::SIZE | gdk::PaintableFlags::CONTENTS
        }

        fn snapshot(&self, snapshot: &gdk::Snapshot, width: f64, height: f64) {
            self.draw(snapshot, width, height, &gdk::RGBA::BLACK);
        }
    }

    impl SymbolicPaintableImpl for PlainEmoji {
        /// In the foreground color GTK passes first, as an icon is.
        fn snapshot_symbolic(
            &self,
            snapshot: &gdk::Snapshot,
            width: f64,
            height: f64,
            colors: &[gdk::RGBA],
        ) {
            let ink = colors.first().copied().unwrap_or(gdk::RGBA::BLACK);
            self.draw(snapshot, width, height, &ink);
        }
    }

    impl PlainEmoji {
        /// The glyph centred by its ink, filling nine tenths of the square
        /// as the color emoji does beside it.
        fn draw(&self, snapshot: &gdk::Snapshot, width: f64, height: f64, ink: &gdk::RGBA) {
            let Some(snapshot) = snapshot.downcast_ref::<gtk::Snapshot>() else {
                return;
            };
            let layout = layout(&self.text.borrow(), width.min(height) * 0.9);
            let scale = f64::from(pango::SCALE);
            let (ink_rect, _) = layout.extents();
            let dx = (width - f64::from(ink_rect.width()) / scale) / 2.0
                - f64::from(ink_rect.x()) / scale;
            let dy = (height - f64::from(ink_rect.height()) / scale) / 2.0
                - f64::from(ink_rect.y()) / scale;
            snapshot.save();
            snapshot.translate(&graphene::Point::new(dx as f32, dy as f32));
            snapshot.append_layout(&layout, ink);
            snapshot.restore();
        }
    }
}

glib::wrapper! {
    pub(crate) struct PlainEmoji(ObjectSubclass<imp::PlainEmoji>)
        @implements gdk::Paintable, gtk::SymbolicPaintable;
}

/// `emoji` in one color in a `size` px square, or `None` when Noto Emoji
/// cannot draw it, for the caller to show it in color instead. An image
/// rather than a picture: an image hands a symbolic paintable the text
/// color of its place, so the emoji turns light on a selected row as the
/// icons beside it do.
pub(crate) fn image(emoji: &str, size: i32) -> Option<gtk::Image> {
    if !covers(emoji) {
        return None;
    }
    let paintable: PlainEmoji = glib::Object::new();
    paintable.imp().text.replace(emoji.to_string());
    let image = gtk::Image::from_paintable(Some(&paintable));
    image.set_pixel_size(size);
    image.set_halign(gtk::Align::Center);
    image.set_valign(gtk::Align::Center);
    Some(image)
}
