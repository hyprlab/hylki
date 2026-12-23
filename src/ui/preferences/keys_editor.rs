//! Settings → System → Customize Shortcuts (#803): a dialog over Settings
//! that lists every action a key can run, under the scheme the Gmail keys
//! switch picks, and gives an action another key when it is clicked. An
//! action can have two: a single key, and one held with Ctrl or Alt.

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use adw::prelude::*;

use crate::i18n::{i18n, i18n_f};
use crate::ui::keymap::{self, Binding, Combo, Group, KeyMode, Scheme};

/// Which of an action's two keys.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Slot {
    Single,
    Held,
}

/// A key that was pressed for an action.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum NewKey {
    Single(gtk::gdk::Key),
    Held(Combo),
}

impl NewKey {
    fn label(self) -> String {
        match self {
            NewKey::Single(key) => keymap::label(key),
            NewKey::Held(combo) => combo.label(),
        }
    }

    fn refusal(self, scheme: Scheme, binding: &Binding) -> Option<String> {
        match self {
            NewKey::Single(key) => keymap::refusal(scheme, key),
            NewKey::Held(combo) => keymap::held_refusal(binding, &combo),
        }
    }

    fn holder(self, scheme: Scheme) -> Option<&'static Binding> {
        match self {
            NewKey::Single(key) => keymap::holder(scheme, key),
            NewKey::Held(combo) => keymap::held_holder(&combo),
        }
    }

    /// The action's other key stays as it is.
    fn assign(self, scheme: Scheme, binding: &Binding) {
        match self {
            NewKey::Single(key) => keymap::assign(scheme, binding, key),
            NewKey::Held(combo) => keymap::held_assign(binding, combo),
        }
    }
}

impl Slot {
    /// Its key as the prompt names it, if it has one.
    fn label(self, scheme: Scheme, binding: &Binding) -> Option<String> {
        match self {
            Slot::Single => binding.keys(scheme).first().map(|k| keymap::label(*k)),
            Slot::Held => binding.held().first().map(Combo::label),
        }
    }

    fn clear(self, scheme: Scheme, binding: &Binding) {
        match self {
            Slot::Single => keymap::clear(scheme, binding),
            Slot::Held => keymap::held_clear(binding),
        }
    }
}

/// One action's row: what it shows changes after any change, since a key
/// given to one action is taken from another.
struct Row {
    binding: &'static Binding,
    single: KeyButton,
    held: KeyButton,
    none: gtk::Label,
    reset: gtk::Button,
}

/// A key of an action, a click on it changing that one.
struct KeyButton {
    button: gtk::Button,
    keys: gtk::ShortcutLabel,
}

impl KeyButton {
    fn new() -> Self {
        let keys = gtk::ShortcutLabel::new("");
        let button = gtk::Button::builder()
            .child(&keys)
            .valign(gtk::Align::Center)
            .visible(false)
            .build();
        button.add_css_class("flat");
        Self { button, keys }
    }

    fn show(&self, accel: &str) {
        self.keys.set_accelerator(accel);
        self.button.set_visible(!accel.is_empty());
    }
}

/// Open the editor over `parent`. `changed` runs after every change, for
/// the app to save it.
pub(super) fn open(parent: &impl IsA<gtk::Widget>, scheme: Scheme, changed: impl Fn() + 'static) {
    let changed: Rc<dyn Fn()> = Rc::new(changed);
    let rows: Rc<RefCell<Vec<Row>>> = Rc::default();
    let restore = gtk::Button::builder()
        .label(i18n("Restore Defaults"))
        .halign(gtk::Align::Center)
        .build();
    restore.add_css_class("pill");

    let refresh: Rc<dyn Fn()> = {
        let rows = rows.clone();
        let restore = restore.clone();
        Rc::new(move || {
            for row in rows.borrow().iter() {
                let keys: Vec<&str> = row
                    .binding
                    .keys(scheme)
                    .into_iter()
                    .map(keymap::accel)
                    .collect();
                row.single.show(&keys.join(" "));
                let held = row.binding.held().first().map(Combo::accel);
                row.held.show(held.as_deref().unwrap_or_default());
                row.none.set_visible(keys.is_empty() && held.is_none());
                row.reset.set_visible(row.binding.is_changed(scheme));
            }
            restore.set_sensitive(keymap::any_changed(scheme));
        })
    };
    let after: Rc<dyn Fn()> = {
        let refresh = refresh.clone();
        Rc::new(move || {
            refresh();
            changed();
        })
    };

    let page = adw::PreferencesPage::new();
    // Above every group, as it is about them all.
    let mut about = i18n(
        "Click an action to give it a single key, or one held with Ctrl or Alt. The arrow keys, the number keys for tags and the composer’s keys are not editable.",
    );
    if keymap::key_mode() == KeyMode::Off {
        about = format!(
            "{about}\n\n{}",
            i18n("Single-key shortcuts are switched off. Turn them on in Settings → System.")
        );
    }
    page.set_description(&about);
    for group in Group::ALL {
        let section = adw::PreferencesGroup::builder()
            .title(i18n(group.title()))
            .build();
        for binding in keymap::bindings(scheme).filter(|b| b.group == group) {
            let row = adw::ActionRow::builder()
                .title(i18n(binding.title(scheme)))
                .activatable(true)
                .build();
            let reset = gtk::Button::builder()
                .icon_name("edit-undo-symbolic")
                .tooltip_text(i18n("Restore Default"))
                .valign(gtk::Align::Center)
                .build();
            reset.add_css_class("flat");
            let none = gtk::Label::new(Some(&i18n("Disabled")));
            none.add_css_class("dim-label");
            let single = KeyButton::new();
            let held = KeyButton::new();
            row.add_suffix(&reset);
            row.add_suffix(&none);
            row.add_suffix(&single.button);
            row.add_suffix(&held.button);
            for (slot, key) in [(Slot::Single, &single), (Slot::Held, &held)] {
                let after = after.clone();
                key.button.connect_clicked(move |button| {
                    ask_key(button, scheme, binding, slot, after.clone())
                });
            }
            {
                let after = after.clone();
                reset.connect_clicked(move |_| {
                    keymap::reset(scheme, binding);
                    after();
                });
            }
            {
                let after = after.clone();
                row.connect_activated(move |row| {
                    let slot = if binding.keys(scheme).is_empty() {
                        Slot::Held
                    } else {
                        Slot::Single
                    };
                    ask_key(row, scheme, binding, slot, after.clone())
                });
            }
            section.add(&row);
            rows.borrow_mut().push(Row {
                binding,
                single,
                held,
                none,
                reset,
            });
        }
        page.add(&section);
    }
    let foot = adw::PreferencesGroup::new();
    foot.add(&restore);
    page.add(&foot);
    {
        let after = after.clone();
        restore.connect_clicked(move |button| confirm_restore(button, scheme, after.clone()));
    }
    refresh();

    let header = adw::HeaderBar::new();
    let view = adw::ToolbarView::new();
    view.add_top_bar(&header);
    view.set_content(Some(&page));
    let dialog = adw::Dialog::builder()
        .title(i18n("Customize Shortcuts"))
        .content_width(560)
        .content_height(680)
        .child(&view)
        .build();
    dialog.present(Some(parent));
}

/// Ask for `binding`'s new key, as GNOME Settings does: a key no other
/// action has is taken at once; one another action has is named first,
/// with Replace. The key goes where its kind belongs whichever `slot` was
/// clicked; that one is what Backspace takes off.
fn ask_key(
    parent: &impl IsA<gtk::Widget>,
    scheme: Scheme,
    binding: &'static Binding,
    slot: Slot,
    after: Rc<dyn Fn()>,
) {
    let title = i18n(binding.title(scheme));
    let has = slot.label(scheme, binding);
    let prompt = match &has {
        Some(key) => i18n_f(
            "Press a key for “{action}”. Backspace removes {key}.",
            &[("action", &title), ("key", key)],
        ),
        None => i18n_f("Press a key for “{action}”.", &[("action", &title)]),
    };
    let dialog = adw::AlertDialog::new(Some(&i18n("Set Shortcut")), Some(&prompt));
    dialog.add_responses(&[
        ("cancel", &i18n("Cancel")),
        ("remove", &i18n("Remove Key")),
        ("replace", &i18n("Replace")),
    ]);
    dialog.set_response_appearance("replace", adw::ResponseAppearance::Suggested);
    dialog.set_response_enabled("replace", false);
    dialog.set_response_enabled("remove", has.is_some());
    dialog.set_close_response("cancel");
    // Ctrl+Shift+F and the rest are pressed here to be given away, not to
    // run what they do now.
    keymap::set_asking(true);
    dialog.connect_closed(|_| keymap::set_asking(false));

    // The key another action has, waiting for Replace.
    let pending: Rc<Cell<Option<NewKey>>> = Rc::default();
    let keys = gtk::EventControllerKey::new();
    // Ahead of the buttons, which would take Space and the letters'
    // mnemonics.
    keys.set_propagation_phase(gtk::PropagationPhase::Capture);
    {
        let dialog = dialog.clone();
        let pending = pending.clone();
        let after = after.clone();
        keys.connect_key_pressed(move |_, keyval, _, state| {
            use gtk::gdk::{Key, ModifierType as M};
            let held = Combo::pressed(keyval, state);
            // Return takes a key another action has, as the body offers;
            // focus is on Cancel, which would take it otherwise.
            if held.is_none() && matches!(keyval, Key::Return | Key::KP_Enter) {
                if let Some(key) = pending.take() {
                    key.assign(scheme, binding);
                    after();
                    dialog.close();
                    return gtk::glib::Propagation::Stop;
                }
            }
            // Escape cancels, and Tab and Return reach the buttons.
            let buttons = held.is_none()
                && matches!(
                    keyval,
                    Key::Return | Key::KP_Enter | Key::Tab | Key::ISO_Left_Tab
                );
            if buttons || keyval == Key::Escape || is_modifier(keyval) {
                return gtk::glib::Propagation::Proceed;
            }
            if held.is_none() && keyval == Key::BackSpace {
                if has.is_some() {
                    slot.clear(scheme, binding);
                    after();
                }
                dialog.close();
                return gtk::glib::Propagation::Stop;
            }
            pending.set(None);
            dialog.set_response_enabled("replace", false);
            if state.contains(M::SUPER_MASK) {
                dialog.set_body(&i18n("This key is not editable."));
                return gtk::glib::Propagation::Stop;
            }
            let key = match held {
                Some(combo) => NewKey::Held(combo),
                None => NewKey::Single(keymap::held(
                    keymap::without_caps_lock(keyval, state),
                    state.contains(M::SHIFT_MASK),
                )),
            };
            if let Some(why) = key.refusal(scheme, binding) {
                dialog.set_body(&why);
                return gtk::glib::Propagation::Stop;
            }
            match key.holder(scheme) {
                Some(other) if other.id != binding.id => {
                    dialog.set_body(&i18n_f(
                        "{key} is already the key for “{action}”. Press Return to replace it, or press another key.",
                        &[
                            ("key", &key.label()),
                            ("action", &i18n(other.title(scheme))),
                        ],
                    ));
                    pending.set(Some(key));
                    dialog.set_response_enabled("replace", true);
                }
                _ => {
                    key.assign(scheme, binding);
                    after();
                    dialog.close();
                }
            }
            gtk::glib::Propagation::Stop
        });
    }
    dialog.add_controller(keys);
    dialog.connect_response(None, move |_, response| match response {
        "remove" => {
            slot.clear(scheme, binding);
            after();
        }
        "replace" => {
            if let Some(key) = pending.take() {
                key.assign(scheme, binding);
                after();
            }
        }
        _ => {}
    });
    dialog.present(Some(parent));
}

/// Shift, Ctrl and the rest held on their own: the key that comes with
/// them is the one to read.
fn is_modifier(key: gtk::gdk::Key) -> bool {
    use gtk::gdk::Key;
    matches!(
        key,
        Key::Shift_L
            | Key::Shift_R
            | Key::Control_L
            | Key::Control_R
            | Key::Alt_L
            | Key::Alt_R
            | Key::Super_L
            | Key::Super_R
            | Key::Meta_L
            | Key::Meta_R
            | Key::Caps_Lock
            | Key::Num_Lock
            | Key::ISO_Level3_Shift
            | Key::ISO_Level5_Shift
    )
}

/// Every action of `scheme` back to its default key, once confirmed.
fn confirm_restore(parent: &gtk::Button, scheme: Scheme, after: Rc<dyn Fn()>) {
    let dialog = adw::AlertDialog::new(
        Some(&i18n("Restore the Default Shortcuts?")),
        Some(&i18n("Every key changed here goes back to its default.")),
    );
    dialog.add_responses(&[("cancel", &i18n("Cancel")), ("restore", &i18n("Restore"))]);
    dialog.set_response_appearance("restore", adw::ResponseAppearance::Destructive);
    dialog.set_close_response("cancel");
    dialog.connect_response(Some("restore"), move |_, _| {
        keymap::reset_all(scheme);
        after();
    });
    dialog.present(Some(parent));
}
