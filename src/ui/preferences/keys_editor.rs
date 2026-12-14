//! Settings → System → Customize Shortcuts (#803): a dialog over Settings
//! that lists every action a single key can run, under the scheme the Gmail
//! keys switch picks, and gives an action another key when it is clicked.

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use adw::prelude::*;

use crate::i18n::{i18n, i18n_f};
use crate::ui::keymap::{self, Binding, Group, Scheme};

/// One action's row: what it shows changes after any change, since a key
/// given to one action is taken from another.
struct Row {
    binding: &'static Binding,
    keys: gtk::ShortcutLabel,
    reset: gtk::Button,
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
                row.keys.set_accelerator(&keys.join(" "));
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
    for group in Group::ALL {
        let section = adw::PreferencesGroup::builder()
            .title(i18n(group.title()))
            .build();
        if group == Group::Move {
            section.set_description(Some(&i18n(
                "Click an action to give it another key. The arrow keys, the number keys for tags and the keys held with Ctrl are not editable.",
            )));
        }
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
            let keys = gtk::ShortcutLabel::new("");
            keys.set_disabled_text(&i18n("Disabled"));
            keys.set_valign(gtk::Align::Center);
            row.add_suffix(&reset);
            row.add_suffix(&keys);
            {
                let after = after.clone();
                reset.connect_clicked(move |_| {
                    keymap::reset(scheme, binding);
                    after();
                });
            }
            {
                let after = after.clone();
                row.connect_activated(move |row| ask_key(row, scheme, binding, after.clone()));
            }
            section.add(&row);
            rows.borrow_mut().push(Row {
                binding,
                keys,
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

    let subtitle = match scheme {
        Scheme::Hylki => i18n("Single-key shortcuts"),
        Scheme::Gmail => i18n("Gmail keys"),
    };
    let header = adw::HeaderBar::new();
    header.set_title_widget(Some(&adw::WindowTitle::new(
        &i18n("Customize Shortcuts"),
        &subtitle,
    )));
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
/// with Replace.
fn ask_key(parent: &adw::ActionRow, scheme: Scheme, binding: &'static Binding, after: Rc<dyn Fn()>) {
    let title = i18n(binding.title(scheme));
    let prompt = i18n_f(
        "Press a key for “{action}”. Backspace removes its key.",
        &[("action", &title)],
    );
    let dialog = adw::AlertDialog::new(Some(&i18n("Set Shortcut")), Some(&prompt));
    dialog.add_responses(&[
        ("cancel", &i18n("Cancel")),
        ("remove", &i18n("Remove Key")),
        ("replace", &i18n("Replace")),
    ]);
    dialog.set_response_appearance("replace", adw::ResponseAppearance::Suggested);
    dialog.set_response_enabled("replace", false);
    dialog.set_response_enabled("remove", !binding.keys(scheme).is_empty());
    dialog.set_close_response("cancel");

    // The key another action has, waiting for Replace.
    let pending: Rc<Cell<Option<gtk::gdk::Key>>> = Rc::default();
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
            // Return takes a key another action has, as the body offers;
            // focus is on Cancel, which would take it otherwise.
            if matches!(keyval, Key::Return | Key::KP_Enter) {
                if let Some(key) = pending.take() {
                    keymap::assign(scheme, binding, key);
                    after();
                    dialog.close();
                    return gtk::glib::Propagation::Stop;
                }
            }
            // Escape cancels, and Tab and Return reach the buttons.
            if matches!(
                keyval,
                Key::Escape | Key::Return | Key::KP_Enter | Key::Tab | Key::ISO_Left_Tab
            ) || is_modifier(keyval)
            {
                return gtk::glib::Propagation::Proceed;
            }
            if state.intersects(M::CONTROL_MASK | M::ALT_MASK | M::SUPER_MASK) {
                dialog.set_body(&i18n(
                    "Keys held with Ctrl or Alt are not editable. Press a key on its own.",
                ));
                return gtk::glib::Propagation::Stop;
            }
            if keyval == Key::BackSpace {
                keymap::clear(scheme, binding);
                after();
                dialog.close();
                return gtk::glib::Propagation::Stop;
            }
            let key = keymap::held(
                keymap::without_caps_lock(keyval, state),
                state.contains(M::SHIFT_MASK),
            );
            pending.set(None);
            dialog.set_response_enabled("replace", false);
            if let Some(why) = keymap::refusal(scheme, key) {
                dialog.set_body(&why);
                return gtk::glib::Propagation::Stop;
            }
            match keymap::holder(scheme, key) {
                Some(other) if other.id != binding.id => {
                    dialog.set_body(&i18n_f(
                        "{key} is already the key for “{action}”. Press Return to replace it, or press another key.",
                        &[
                            ("key", &keymap::label(key)),
                            ("action", &i18n(other.title(scheme))),
                        ],
                    ));
                    pending.set(Some(key));
                    dialog.set_response_enabled("replace", true);
                }
                _ => {
                    keymap::assign(scheme, binding, key);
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
            keymap::clear(scheme, binding);
            after();
        }
        "replace" => {
            if let Some(key) = pending.take() {
                keymap::assign(scheme, binding, key);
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
