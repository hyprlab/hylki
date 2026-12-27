//! A key held with Ctrl or Alt, or a function key: how one is read from a
//! key press, written to the settings file and to GTK, and shown.

use gtk::gdk::{Key, ModifierType as M};

/// A key and the modifiers held with it. A letter is always the small one,
/// its Shift among the modifiers; a symbol never has Shift, which the
/// keyboard layout may or may not need to type it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(crate) struct Combo {
    pub(crate) key: Key,
    pub(crate) mods: M,
}

const HELD: [(M, &str, &str); 3] = [
    (M::CONTROL_MASK, "<Control>", "Ctrl+"),
    (M::ALT_MASK, "<Alt>", "Alt+"),
    (M::SHIFT_MASK, "<Shift>", "Shift+"),
];

fn is_function_key(key: Key) -> bool {
    key.name()
        .and_then(|n| n.strip_prefix('F').and_then(|n| n.parse::<u8>().ok()))
        .is_some()
}

fn is_symbol(key: Key) -> bool {
    key.to_upper() == key.to_lower()
        && key
            .to_unicode()
            .is_some_and(|c| !c.is_control() && !c.is_whitespace())
}

impl Combo {
    /// The combination a key press is, or `None` for a key on its own:
    /// those are the single keys' and the focused widget's.
    pub(crate) fn pressed(keyval: Key, state: M) -> Option<Self> {
        let mut mods = state & (M::CONTROL_MASK | M::ALT_MASK | M::SHIFT_MASK | M::SUPER_MASK);
        if mods.contains(M::SUPER_MASK) {
            return None;
        }
        // Shift+Tab has a keyval of its own.
        let key = if keyval == Key::ISO_Left_Tab {
            mods |= M::SHIFT_MASK;
            Key::Tab
        } else {
            keyval.to_lower()
        };
        if is_symbol(key) {
            mods -= M::SHIFT_MASK;
        }
        let held = mods.intersects(M::CONTROL_MASK | M::ALT_MASK);
        (held || is_function_key(key)).then_some(Self { key, mods })
    }

    /// Read back what [`Self::accel`] wrote. GTK's own parser wants a
    /// display, which the tests have none of.
    pub(crate) fn parse(accel: &str) -> Option<Self> {
        let mut mods = M::empty();
        let mut rest = accel;
        while rest.starts_with('<') {
            let (mask, name, _) = HELD.iter().find(|(_, name, _)| rest.starts_with(name))?;
            mods |= *mask;
            rest = &rest[name.len()..];
        }
        Self::pressed(Key::from_name(rest)?, mods)
    }

    /// As a GTK accelerator: `<Control><Shift>r`.
    pub(crate) fn accel(&self) -> String {
        let mut out = String::new();
        for (mask, name, _) in HELD {
            if self.mods.contains(mask) {
                out.push_str(name);
            }
        }
        out + &self.key.name().map(|n| n.to_string()).unwrap_or_default()
    }

    /// As the lists and the documentation write it: `Ctrl+Shift+R`.
    pub(crate) fn label(&self) -> String {
        let mut out = String::new();
        for (mask, _, name) in HELD {
            if self.mods.contains(mask) {
                out.push_str(name);
            }
        }
        out + &match self.key {
            Key::Left => "←".to_string(),
            Key::Right => "→".to_string(),
            Key::Up => "↑".to_string(),
            Key::Down => "↓".to_string(),
            key => match key.to_unicode() {
                Some(c) if !c.is_control() && !c.is_whitespace() => c.to_uppercase().to_string(),
                _ => key.name().map(|n| n.replace('_', " ")).unwrap_or_default(),
            },
        }
    }

    pub(crate) fn is_tab(&self) -> bool {
        self.key == Key::Tab
    }

    /// Ctrl+Y, the other redo of text fields and the composer.
    pub(crate) fn redoes_text(&self) -> bool {
        self.key == Key::y && self.mods == M::CONTROL_MASK
    }

    /// Whether a text field does something of its own with it: moves the
    /// focus, moves by words, deletes one.
    pub(crate) fn edits_text(&self) -> bool {
        self.is_tab()
            || (self.mods.contains(M::CONTROL_MASK)
                && matches!(
                    self.key,
                    Key::Left
                        | Key::Right
                        | Key::Up
                        | Key::Down
                        | Key::Home
                        | Key::End
                        | Key::BackSpace
                        | Key::Delete
                        | Key::space
                ))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_press_reads_the_same_on_any_layout() {
        let ctrl = M::CONTROL_MASK;
        let shift = M::SHIFT_MASK;
        let combo = |s| Combo::parse(s).unwrap();
        // Shift arrives as the capital, Caps Lock as well without it.
        assert_eq!(Combo::pressed(Key::R, ctrl | shift), Some(combo("<Control><Shift>r")));
        assert_eq!(Combo::pressed(Key::R, ctrl | M::LOCK_MASK), Some(combo("<Control>r")));
        // A symbol is itself, however the layout types it.
        assert_eq!(Combo::pressed(Key::plus, ctrl | shift), Some(combo("<Control>plus")));
        assert_eq!(Combo::pressed(Key::_1, ctrl | shift), Some(combo("<Control>1")));
        assert_eq!(
            Combo::pressed(Key::ISO_Left_Tab, ctrl | shift),
            Some(combo("<Control><Shift>Tab"))
        );
        // Keys on their own are not held keys, function keys apart.
        assert_eq!(Combo::pressed(Key::r, M::empty()), None);
        assert_eq!(Combo::pressed(Key::Delete, shift), None);
        assert!(Combo::pressed(Key::F9, M::empty()).is_some());
        assert!(combo("<Control>y").redoes_text());
        assert!(!combo("<Control><Shift>y").redoes_text());
        assert_eq!(Combo::pressed(Key::r, M::SUPER_MASK | ctrl), None);
    }

    #[test]
    fn it_reads_back_what_it_writes() {
        for s in ["<Control>r", "<Control><Alt>1", "<Control><Shift>Tab", "F9", "<Alt>Left"] {
            assert_eq!(Combo::parse(s).unwrap().accel(), s);
        }
        assert_eq!(Combo::parse("r"), None);
        assert_eq!(Combo::parse("<Hyper>r"), None);
        assert_eq!(Combo::parse("<Control>nokey"), None);
        for (accel, label) in [
            ("<Control><Shift>r", "Ctrl+Shift+R"),
            ("<Control><Alt>1", "Ctrl+Alt+1"),
            ("<Alt>Left", "Alt+←"),
            ("<Control>plus", "Ctrl++"),
            ("<Control>comma", "Ctrl+,"),
            ("<Control>Page_Up", "Ctrl+Page Up"),
            ("F5", "F5"),
        ] {
            assert_eq!(Combo::parse(accel).unwrap().label(), label);
        }
    }
}
