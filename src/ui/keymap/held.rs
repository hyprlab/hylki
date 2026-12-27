//! The keys held with Ctrl or Alt, and the function keys (#824): what each
//! runs, with Settings' changes, and which keys cannot be given away. One
//! set for both schemes, working whether or not single keys are on.

use std::cell::{Cell, RefCell};
use std::collections::HashMap;

use gtk::gdk::{Key, ModifierType as M};

use super::bindings::{all, Binding, CHANGES};
use super::combo::Combo;
use super::{Command, Shortcut};
use crate::i18n::i18n;

/// What no setting changes, as the action that has it: GTK gets these from
/// [`install`] with the rest.
const FIXED_ACCELS: [(&str, &[&str]); 3] = [
    ("app.quit", &["<Ctrl>q"]),
    ("window.close", &["<Ctrl>w"]),
    // Both spellings, because layouts disagree about whether Ctrl+Shift+/
    // arrives as `question` or as `slash`; F1 is the GNOME convention.
    (
        "win.shortcuts",
        &[
            "<Ctrl>question",
            "<Ctrl><Shift>question",
            "<Ctrl>slash",
            "<Ctrl><Shift>slash",
            "F1",
        ],
    ),
];

/// Keys that mean the same in every window or belong to GTK, and the
/// calendar's Ctrl+1 to Ctrl+5.
const FIXED: &[&str] = &[
    "<Control>a",
    "<Control>c",
    "<Control>v",
    "<Control>x",
    "<Control>z",
    "<Control><Shift>z",
    "<Control>q",
    "<Control>w",
    "<Control>question",
    "<Control>slash",
    "<Control>1",
    "<Control>2",
    "<Control>3",
    "<Control>4",
    "<Control>5",
    "<Control>Insert",
    "F1",
    "F10",
    "<Shift>F10",
];

/// The composer's own keys.
const COMPOSER: &[&str] = &[
    "<Control>b",
    "<Control>i",
    "<Control>u",
    "<Control>y",
    "<Control>f",
    "<Control>g",
    "<Control><Shift>g",
    "<Control><Shift>v",
    "<Control>period",
    "<Control>semicolon",
    "<Control>Return",
    "<Control>KP_Enter",
    "<Control><Shift>a",
    "<Control><Shift>b",
    "<Control><Shift>c",
    "<Control><Shift>m",
    "<Control><Shift>t",
];

/// Those, as the table spells each and as it is shown.
#[cfg(test)]
pub(crate) fn composer_keys() -> Vec<(&'static str, String)> {
    let shown = |s: &str| Combo::parse(s).map(|c| c.label().replace("Return", "Enter"));
    COMPOSER.iter().map(|s| (*s, shown(s).unwrap_or_default())).collect()
}

fn lists(table: &[&str], combo: &Combo) -> bool {
    table.iter().any(|s| Combo::parse(s).as_ref() == Some(combo))
}

thread_local! {
    /// The editor is waiting for a key, which must reach it and not run
    /// what it does now.
    static ASKING: Cell<bool> = const { Cell::new(false) };
    static HELD_ACCELS: RefCell<HashMap<Combo, &'static str>> = Default::default();
}

impl Binding {
    fn held_defaults(&self) -> Vec<Combo> {
        self.held.iter().filter_map(|s| Combo::parse(s)).collect()
    }

    /// The keys that run it now, the one to show first.
    pub(crate) fn held(&self) -> Vec<Combo> {
        CHANGES.with(|c| {
            let c = c.borrow();
            if let Some(keys) = c.held.get(self.id) {
                return keys.iter().filter_map(|s| Combo::parse(s)).collect();
            }
            // A default a later version adds gives way to the action that
            // was given the key before.
            self.held_defaults()
                .into_iter()
                .filter(|k| {
                    !c.held
                        .iter()
                        .any(|(id, keys)| {
                            id != self.id && keys.iter().any(|s| Combo::parse(s).as_ref() == Some(k))
                        })
                })
                .collect()
        })
    }

    pub(crate) fn held_changed(&self) -> bool {
        CHANGES.with(|c| c.borrow().held.contains_key(self.id))
    }

    /// Whether its key is caught ahead of what has the focus, a composer or
    /// a text field included.
    fn comes_first(&self) -> bool {
        self.accel_action.is_some() || matches!(self.action, Shortcut::Run(Command::Palette(_)))
    }
}

/// The action `combo` runs.
pub(crate) fn held_holder(combo: &Combo) -> Option<&'static Binding> {
    all().find(|b| b.held().contains(combo))
}

/// What a key press with Ctrl or Alt runs, unless GTK runs it itself as an
/// accelerator.
pub(crate) fn held_shortcut(keyval: Key, state: M) -> Option<(Combo, Shortcut)> {
    if ASKING.get() {
        return None;
    }
    let combo = Combo::pressed(keyval, state)?;
    held_holder(&combo)
        .filter(|b| b.accel_action.is_none())
        .map(|b| (combo, b.action))
}

/// As [`held_shortcut`], for a message's own window: the main window's
/// actions, Print among them, are not in reach of its accelerators.
pub(crate) fn held_shortcut_anywhere(keyval: Key, state: M) -> Option<Shortcut> {
    held_holder(&Combo::pressed(keyval, state)?).map(|b| b.action)
}

fn binding_of(action: Shortcut) -> Option<&'static Binding> {
    all().find(|b| b.action == action)
}

/// The key to show for `action`.
pub(crate) fn held_key(action: Shortcut) -> Option<Combo> {
    binding_of(action)?.held().first().copied()
}

/// The key as a GTK accelerator for a menu entry, which wants a
/// `&'static str`: there is one per key ever bound.
pub(crate) fn held_accel(combo: Combo) -> &'static str {
    HELD_ACCELS.with(|a| {
        *a.borrow_mut()
            .entry(combo)
            .or_insert_with(|| Box::leak(combo.accel().into_boxed_str()))
    })
}

/// Every key of `action`, for a GTK trigger.
pub(crate) fn held_accels(action: Shortcut) -> Vec<String> {
    binding_of(action)
        .map(|b| b.held().iter().map(Combo::accel).collect())
        .unwrap_or_default()
}

/// Whether `action` is still on the key it came with, which translated
/// texts name.
pub(crate) fn held_is_default(action: Shortcut) -> bool {
    binding_of(action).is_some_and(|b| b.held().first() == b.held_defaults().first())
}

/// The action GTK or a menu knows as `name`, as `app.focus-mode`.
pub(crate) fn action_named(name: &str) -> Option<Shortcut> {
    all()
        .find(|b| b.accel_action == Some(name) || b.menu_action == Some(name))
        .map(|b| b.action)
}

/// Why `combo` cannot be given to `b`, if it cannot. A key it came with can
/// always come back.
pub(crate) fn held_refusal(b: &Binding, combo: &Combo) -> Option<String> {
    if b.held_defaults().contains(combo) {
        return None;
    }
    if lists(FIXED, combo) || combo.key == Key::Escape {
        return Some(i18n("This key is not editable."));
    }
    if b.comes_first() && (combo.edits_text() || lists(COMPOSER, combo)) {
        return Some(i18n("Text fields and the composer need this key."));
    }
    None
}

/// Give `b` the one key `combo`, taking it from any other action.
pub(crate) fn held_assign(b: &Binding, combo: Combo) {
    take_from_others(b, &combo);
    set_held(b, &[combo]);
}

pub(crate) fn held_clear(b: &Binding) {
    set_held(b, &[]);
}

/// Give `b` its default keys back, taking them from any other action.
pub(super) fn held_reset(b: &Binding) {
    CHANGES.with(|c| c.borrow_mut().held.remove(b.id));
    for combo in b.held_defaults() {
        take_from_others(b, &combo);
    }
}

fn take_from_others(b: &Binding, combo: &Combo) {
    for other in all().filter(|o| o.id != b.id) {
        let keys = other.held();
        if keys.contains(combo) {
            let left: Vec<Combo> = keys.into_iter().filter(|k| k != combo).collect();
            set_held(other, &left);
        }
    }
}

/// Note `keys` for `b`; keys that are its defaults are no change at all.
fn set_held(b: &Binding, keys: &[Combo]) {
    CHANGES.with(|c| {
        let held = &mut c.borrow_mut().held;
        if keys == b.held_defaults() {
            held.remove(b.id);
        } else {
            held.insert(b.id.to_string(), keys.iter().map(Combo::accel).collect());
        }
    });
}

/// Give GTK the accelerators as they are now. Real accelerators, matched
/// before the key reaches what has the focus, so they work in a message too.
pub(crate) fn install() {
    use gtk::prelude::GtkApplicationExt;
    let app = relm4::main_application();
    let asking = ASKING.get();
    for (action, keys) in FIXED_ACCELS {
        app.set_accels_for_action(action, if asking { &[] } else { keys });
    }
    for b in all() {
        let Some(action) = b.accel_action else { continue };
        let keys: Vec<String> = if asking {
            Vec::new()
        } else {
            b.held().iter().map(Combo::accel).collect()
        };
        let keys: Vec<&str> = keys.iter().map(String::as_str).collect();
        app.set_accels_for_action(action, &keys);
    }
}

/// While the editor asks for a key, no key runs anything.
pub(crate) fn set_asking(on: bool) {
    ASKING.set(on);
    install();
}

#[cfg(test)]
mod tests {
    use super::super::bindings::{key_changes, reset, set_key_changes, Scheme};
    use super::*;
    use crate::config::KeyChanges;

    fn binding(id: &str) -> &'static Binding {
        all().find(|b| b.id == id).unwrap()
    }

    fn combo(s: &str) -> Combo {
        Combo::parse(s).unwrap()
    }

    fn runs(s: &str) -> Option<&'static str> {
        held_holder(&combo(s)).map(|b| b.id)
    }

    #[test]
    fn every_default_is_a_key_of_one_action() {
        let mut seen = std::collections::HashSet::new();
        for b in all() {
            assert_eq!(b.held_defaults().len(), b.held.len(), "{}", b.id);
            for k in b.held_defaults() {
                assert!(seen.insert(k), "{} twice", k.label());
                assert!(!lists(FIXED, &k), "{} is fixed", k.label());
            }
        }
        for s in FIXED.iter().chain(COMPOSER) {
            assert!(Combo::parse(s).is_some(), "{s}");
        }
    }

    #[test]
    fn the_defaults_follow_other_mail_apps() {
        set_key_changes(KeyChanges::default());
        // #328, #785, #824, #888, PR #834.
        for (key, id) in [
            ("<Control>n", "compose"),
            ("<Control><Shift>n", "new-from-template"),
            ("<Control>r", "reply"),
            ("<Control><Shift>r", "reply-all"),
            ("<Control>u", "view-source"),
            ("<Control><Shift>t", "plain-text"),
            ("<Control>t", "group-conversations"),
            ("<Control>i", "remote-content"),
            ("<Control>y", "apply-filters"),
            ("<Control>h", "recently-read"),
            ("<Control><Shift>Tab", "recently-read"),
            ("<Alt>Left", "go-back"),
            ("F5", "check-mail"),
        ] {
            assert_eq!(runs(key), Some(id), "{key}");
        }
        assert_eq!(runs("<Control><Shift>u"), None);
        assert_eq!(runs("<Control><Shift>i"), None);
    }

    #[test]
    fn a_held_key_moves_and_leaves_the_single_keys_alone() {
        set_key_changes(KeyChanges::default());
        held_assign(binding("archive"), combo("<Control>r"));
        assert_eq!(runs("<Control>r"), Some("archive"));
        assert!(binding("reply").held().is_empty());
        for scheme in [Scheme::Hylki, Scheme::Gmail] {
            assert!(!binding("reply").keys(scheme).is_empty());
            assert!(!binding("archive").keys(scheme).is_empty());
        }
        let saved = key_changes();
        assert_eq!(saved.held["archive"], vec!["<Control>r".to_string()]);
        assert!(saved.held["reply"].is_empty());
        assert!(saved.hylki.is_empty() && saved.gmail.is_empty());
        assert!(!held_is_default(Shortcut::Reply));

        reset(Scheme::Hylki, binding("reply"));
        assert_eq!(runs("<Control>r"), Some("reply"));
        assert!(held_is_default(Shortcut::Reply));
        assert!(binding("archive").held().is_empty());
        assert!(key_changes().is_empty());

        // Taking one of two keys leaves the other.
        held_assign(binding("star"), combo("<Control>h"));
        assert_eq!(runs("<Control><Shift>Tab"), Some("recently-read"));
        assert_eq!(held_key(Shortcut::RecentlyRead), Some(combo("<Control><Shift>Tab")));
        set_key_changes(KeyChanges::default());
    }

    /// A default a later version brings does not take a key given away
    /// before it.
    #[test]
    fn a_change_beats_a_default() {
        let mut changes = KeyChanges::default();
        changes.held.insert("star".into(), vec!["<Control>t".into()]);
        set_key_changes(changes);
        assert_eq!(runs("<Control>t"), Some("star"));
        assert!(binding("group-conversations").held().is_empty());
        set_key_changes(KeyChanges::default());
    }

    #[test]
    fn some_held_keys_are_not_for_giving() {
        let refused = |id: &str, key: &str| held_refusal(binding(id), &combo(key)).is_some();
        for key in ["<Control>c", "<Control>z", "<Control>q", "F1", "<Control>1"] {
            assert!(refused("archive", key), "{key}");
        }
        // The composer keeps its keys from an accelerator, which would come
        // first; an ordinary key is left to it there anyway.
        assert!(refused("focus-mode", "<Control>b"));
        assert!(refused("command-palette", "<Control>b"));
        assert!(refused("focus-mode", "<Control>y"));
        assert!(!refused("archive", "<Control>y"));
        assert!(refused("focus-mode", "<Control>Left"));
        assert!(!refused("archive", "<Control>b"));
        // Its own key always comes back.
        assert!(!refused("show-accounts", "<Control><Shift>a"));
        assert!(!refused("search", "<Control>f"));
        assert!(!refused("focus-mode", "<Control>e"));
    }
}
