//! The emoji chooser of the one-line text fields (the subject, the search
//! fields, the names in Settings), opened at the cursor.
//!
//! GTK opens a field's chooser (Ctrl+., Ctrl+; or Insert Emoji in its menu)
//! pointing at the middle of the whole field, wherever the cursor is. It
//! takes the chooser stored on the field under `gtk-emoji-chooser`, making
//! one only when there is none, and pops it up as it is. So just before GTK
//! opens it, the app makes the field's chooser itself if it has none yet,
//! and points it at the cursor. A chooser is made on first use and kept by
//! its field, as GTK does: it builds a button for every emoji there is, so
//! one per field the focus merely passes through would be too many, and one
//! moved between fields never appears again (GTK 4.22).
//!
//! Multi-line text views point theirs at the cursor themselves, but the app
//! makes it all the same, the same way: every chooser in the app carries
//! the Color / One Color control and puts the emoji in as chosen there
//! ([`style`], #821). The composer's body has its own (`rich_editor`, #348).
//!
//! However they were made, choosers are let go of a while after the last
//! one closed: see [`release`].

mod release;
pub(crate) mod style;

use gtk::glib;
use gtk::prelude::*;

/// GTK's key for a field's chooser (gtktext.c).
const KEY: &std::ffi::CStr = c"gtk-emoji-chooser";

/// Set up the text fields of every window, those open now and those still
/// to come. Not every window is the application's (Settings is not), so
/// this goes by GTK's list of all of them.
pub(crate) fn follow_all() {
    release::install();
    let windows = gtk::Window::toplevels();
    let each = |model: &gtk::gio::ListModel, from: u32, count: u32| {
        for i in from..from + count {
            if let Some(w) = model.item(i).and_downcast::<gtk::Window>() {
                follow(&w);
            }
        }
    };
    each(&windows, 0, windows.n_items());
    windows.connect_items_changed(move |model, pos, _, added| each(model, pos, added));
}

/// Have `window` set up each text field it focuses, once.
fn follow(window: &gtk::Window) {
    unsafe {
        if window.data::<bool>("hylki-emoji-follow").is_some() {
            return;
        }
        window.set_data("hylki-emoji-follow", true);
    }
    window.connect_focus_widget_notify(|w| {
        if let Some(focus) = gtk::prelude::GtkWindowExt::focus(w) {
            if focus.is::<gtk::Text>() || focus.is::<gtk::TextView>() {
                watch(&focus);
            }
        }
    });
}

/// Ready `text`'s chooser (a field's or a text view's) before each of GTK's
/// two ways of opening it: its keys (caught on the way down, before the
/// field's own binding acts on them) and its menu (a right-click, ahead of
/// the menu's own gesture).
fn watch(text: &gtk::Widget) {
    // Once per field.
    unsafe {
        if text.data::<bool>("hylki-emoji-watch").is_some() {
            return;
        }
        text.set_data("hylki-emoji-watch", true);
    }
    let keys = gtk::EventControllerKey::new();
    keys.set_propagation_phase(gtk::PropagationPhase::Capture);
    keys.connect_key_pressed(|k, keyval, _, state| {
        use gtk::gdk::{Key, ModifierType};
        let mods = state
            & (ModifierType::CONTROL_MASK | ModifierType::SHIFT_MASK | ModifierType::ALT_MASK);
        if mods == ModifierType::CONTROL_MASK && matches!(keyval, Key::period | Key::semicolon) {
            if let Some(text) = k.widget() {
                ready(&text);
            }
        }
        glib::Propagation::Proceed
    });
    text.add_controller(keys);
    let click = gtk::GestureClick::new();
    click.set_button(gtk::gdk::BUTTON_SECONDARY);
    click.set_propagation_phase(gtk::PropagationPhase::Capture);
    click.connect_pressed(|g, _, _, _| {
        if let Some(text) = g.widget() {
            ready(&text);
        }
    });
    text.add_controller(click);
}

/// Whether a field takes emoji at all: not a password, a number or a PIN,
/// and not one that says so itself.
fn takes_emoji(text: &gtk::Text) -> bool {
    use gtk::{InputHints, InputPurpose};
    text.is_editable()
        && text.property::<bool>("visibility")
        && !text.input_hints().contains(InputHints::NO_EMOJI)
        && !matches!(
            text.input_purpose(),
            InputPurpose::Number
                | InputPurpose::Digits
                | InputPurpose::Phone
                | InputPurpose::Pin
                | InputPurpose::Password
        )
}

/// Make the chooser of `widget`, a field or a text view, if it has none;
/// a field's is pointed at the cursor too.
fn ready(widget: &gtk::Widget) {
    if let Some(view) = widget.downcast_ref::<gtk::TextView>() {
        if view.is_editable()
            && !view.input_hints().contains(gtk::InputHints::NO_EMOJI)
            && stored(view).is_none()
        {
            make_for_view(view);
        }
        return;
    }
    let Some(text) = widget.downcast_ref::<gtk::Text>() else {
        return;
    };
    if !takes_emoji(text) {
        return;
    }
    let chooser = stored(text).unwrap_or_else(|| make(text));
    let (strong, _) = text.compute_cursor_extents(text.position().max(0) as usize);
    chooser.set_pointing_to(Some(&gtk::gdk::Rectangle::new(
        strong.x() as i32,
        strong.y() as i32,
        1,
        strong.height().max(1.0) as i32,
    )));
}

/// The chooser stored on a text field or text view, whoever made it.
fn stored(owner: &impl IsA<glib::Object>) -> Option<gtk::EmojiChooser> {
    use glib::translate::{FromGlibPtrNone, ToGlibPtr};
    let obj: *mut glib::gobject_ffi::GObject = owner.upcast_ref::<glib::Object>().to_glib_none().0;
    let ptr = unsafe { glib::gobject_ffi::g_object_get_data(obj, KEY.as_ptr()) };
    if ptr.is_null() {
        return None;
    }
    let widget: gtk::Widget =
        unsafe { gtk::Widget::from_glib_none(ptr as *mut gtk::ffi::GtkWidget) };
    widget.downcast().ok()
}

/// A chooser for `text`, made and stored as GTK makes its own: parented to
/// the field, which unparents it when it goes, and stored with no
/// reference of its own. The emoji replaces the selection at the cursor.
fn make(text: &gtk::Text) -> gtk::EmojiChooser {
    let chooser = new_stored(text.upcast_ref());
    let weak = text.downgrade();
    chooser.connect_emoji_picked(move |_, emoji| {
        let Some(text) = weak.upgrade() else { return };
        text.delete_selection();
        let mut pos = text.position();
        text.insert_text(&as_chosen(emoji), &mut pos);
        text.set_position(pos);
    });
    chooser
}

/// A text view's chooser, made and stored as GTK makes its own
/// (gtktextview.c), which then points it at the cursor and opens it. The
/// emoji replaces the selection, as one undoable step.
fn make_for_view(view: &gtk::TextView) -> gtk::EmojiChooser {
    let chooser = new_stored(view.upcast_ref());
    let weak = view.downgrade();
    chooser.connect_emoji_picked(move |_, emoji| {
        let Some(view) = weak.upgrade() else { return };
        let buffer = view.buffer();
        let editable = view.is_editable();
        buffer.begin_user_action();
        buffer.delete_selection(true, editable);
        buffer.insert_interactive_at_cursor(&as_chosen(emoji), editable);
        buffer.end_user_action();
    });
    chooser
}

/// A chooser with the Color / One Color control, parented to `owner` and
/// stored on it under GTK's key with no reference of its own: the owner
/// unparents it when it goes.
fn new_stored(owner: &gtk::Widget) -> gtk::EmojiChooser {
    use glib::translate::ToGlibPtr;
    let chooser = gtk::EmojiChooser::new();
    release::made();
    style::add_control(&chooser, style::one_color(), |_| {});
    chooser.set_parent(owner);
    let obj: *mut glib::gobject_ffi::GObject =
        owner.upcast_ref::<glib::Object>().to_glib_none().0;
    let ptr: *mut gtk::ffi::GtkEmojiChooser = chooser.to_glib_none().0;
    unsafe { glib::gobject_ffi::g_object_set_data(obj, KEY.as_ptr(), ptr as glib::ffi::gpointer) };
    chooser
}

/// `emoji` as the choosers' Color / One Color last said: for a chooser
/// that puts text in, whose control is always the remembered one.
pub(crate) fn as_chosen(emoji: &str) -> String {
    crate::ui::plain_emoji::styled(emoji, style::one_color())
}

/// Build `text`'s chooser without showing it, as the account form used to
/// at startup, for the memory probe: opening one from a timer is not
/// possible on Wayland, where a popup answers to a key press or click.
pub(crate) fn build_on(text: &gtk::Text) {
    ready(text.upcast_ref());
}

/// Start the wait after which unused choosers are let go of, as a chooser
/// closing does, for the memory probe.
pub(crate) fn release_later() {
    release::schedule();
}

/// The user is done with a place that offered an emoji chooser (an editor
/// page closing): let the chooser and its glyphs go shortly, not after the
/// usual five minutes.
pub(crate) fn done() {
    release::soon();
}

/// Give `button` an emoji chooser made only when it is opened, so that one
/// nobody opens costs nothing, and that [`release`] may take back once it
/// has gone unused. Each time it opens, its Color / One Color control is
/// set from `current`, the look of the emoji already chosen (`None` with
/// none: the remembered choice). `on_pick` gets the emoji chosen, in the
/// look the control shows; `on_style` hears the control change, for the
/// emoji already chosen to take the new look.
pub(crate) fn lazy_button(
    button: &gtk::MenuButton,
    current: impl Fn() -> Option<bool> + 'static,
    on_pick: impl Fn(&str) + 'static,
    on_style: impl Fn(bool) + 'static,
) {
    let current = std::rc::Rc::new(current);
    let on_pick = std::rc::Rc::new(on_pick);
    let on_style = std::rc::Rc::new(on_style);
    button.set_create_popup_func(move |btn| {
        let one = current().unwrap_or_else(style::one_color);
        if let Some(chooser) = btn.popover().and_downcast::<gtk::EmojiChooser>() {
            style::set_shown(&chooser, one);
            return;
        }
        let chooser = gtk::EmojiChooser::new();
        release::made();
        let shown = std::rc::Rc::new(std::cell::Cell::new(one));
        {
            let (shown, on_style) = (shown.clone(), on_style.clone());
            style::add_control(&chooser, one, move |one| {
                shown.set(one);
                on_style(one);
            });
        }
        let on_pick = on_pick.clone();
        let shown_now = shown.clone();
        chooser.connect_emoji_picked(move |_, emoji| {
            on_pick(&crate::ui::plain_emoji::styled(emoji, shown_now.get()))
        });
        // The control set from `current` on a later opening, quietly.
        chooser.connect_map(move |c| shown.set(style::shown(c)));
        btn.set_popover(Some(&chooser));
    });
    unsafe { button.set_data(release::LAZY, true) };
}
