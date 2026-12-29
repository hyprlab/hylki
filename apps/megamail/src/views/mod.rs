//! Atomic GPUI Fast retained views for MegaMail (Adobe Spectrum 2 design system).

pub mod blitz_pane;
pub mod catch_up;
pub mod command_palette;
pub mod composer;
pub mod files_view;
pub mod html_pane;
pub mod nav_rail;
pub mod settings_modal;
pub mod setup_modal;
pub mod signature_editor;
pub mod subscriptions_view;
pub mod thread_list;
pub mod thread_reader;
pub mod workspace;

use std::cell::RefCell;
use std::rc::Rc;

use gpui_kit::{Action, App, KeyBinding, KeyBindingContextPredicate, Keystroke};

use crate::store::{DmarcStatus, UserPrefs};
use crate::ui::atoms::TrustLevel;

gpui_kit::actions!(
    megamail,
    [
        NextThread,
        PrevThread,
        OpenThread,
        BackToList,
        Archive,
        Trash,
        ToggleStar,
        TogglePin,
        ToggleRead,
        Compose,
        Reply,
        ReplyAll,
        Forward,
        ScreenerAllow,
        ScreenerBlock,
        CycleLayout,
        CycleReaderMode,
        ToggleNav,
        OpenPalette,
        OpenSettings,
        FocusSearch,
        Unsubscribe,
        Undo,
        ToggleShortcuts,
        SyncNow,
        SelectAll,
        Escape,
        NoopShortcut,
    ]
);

/// Declarative metadata for a user-customizable keyboard shortcut.
#[derive(Clone, Copy, Debug)]
pub struct KeybindSpec {
    pub id: &'static str,
    pub label: &'static str,
    pub category: &'static str,
    pub default_key: &'static str,
    pub context: &'static str,
}

/// All customizable workspace shortcuts in display order (shared by Settings -> Keybinds,
/// Shortcuts cheat sheet, Command Palette badges, and live GPUI keymap binding).
pub const KEYBIND_SPECS: &[KeybindSpec] = &[
    KeybindSpec {
        id: "compose",
        label: "Compose new message",
        category: "Compose",
        default_key: "c",
        context: "Workspace && !Input",
    },
    KeybindSpec {
        id: "reply",
        label: "Reply to sender",
        category: "Compose",
        default_key: "r",
        context: "Workspace && !Input",
    },
    KeybindSpec {
        id: "reply-all",
        label: "Reply all",
        category: "Compose",
        default_key: "a",
        context: "Workspace && !Input",
    },
    KeybindSpec {
        id: "forward",
        label: "Forward thread",
        category: "Compose",
        default_key: "f",
        context: "Workspace && !Input",
    },
    KeybindSpec {
        id: "archive",
        label: "Done / Archive",
        category: "Triage",
        default_key: "e",
        context: "Workspace && !Input",
    },
    KeybindSpec {
        id: "trash",
        label: "Move to Trash",
        category: "Triage",
        default_key: "#",
        context: "Workspace && !Input",
    },
    KeybindSpec {
        id: "star",
        label: "Toggle star",
        category: "Triage",
        default_key: "s",
        context: "Workspace && !Input",
    },
    KeybindSpec {
        id: "pin",
        label: "Pin / Unpin thread",
        category: "Triage",
        default_key: "p",
        context: "Workspace && !Input",
    },
    KeybindSpec {
        id: "read",
        label: "Toggle read / unread",
        category: "Triage",
        default_key: "u",
        context: "Workspace && !Input",
    },
    KeybindSpec {
        id: "undo",
        label: "Undo last action",
        category: "Triage",
        default_key: "z",
        context: "Workspace && !Input",
    },
    KeybindSpec {
        id: "unsubscribe",
        label: "One-click unsubscribe",
        category: "Triage",
        default_key: "ctrl-u",
        context: "Workspace",
    },
    KeybindSpec {
        id: "select-all",
        label: "Select all visible",
        category: "Triage",
        default_key: "ctrl-a",
        context: "Workspace && !Input",
    },
    KeybindSpec {
        id: "screener-allow",
        label: "Screener: Allow sender",
        category: "Screener",
        default_key: "y",
        context: "Workspace && !Input",
    },
    KeybindSpec {
        id: "screener-block",
        label: "Screener: Block sender",
        category: "Screener",
        default_key: "n",
        context: "Workspace && !Input",
    },
    KeybindSpec {
        id: "next-thread",
        label: "Next thread",
        category: "Navigate",
        default_key: "j",
        context: "Workspace && !Input",
    },
    KeybindSpec {
        id: "prev-thread",
        label: "Previous thread",
        category: "Navigate",
        default_key: "k",
        context: "Workspace && !Input",
    },
    KeybindSpec {
        id: "focus-search",
        label: "Focus search",
        category: "Navigate",
        default_key: "/",
        context: "Workspace && !Input",
    },
    KeybindSpec {
        id: "palette",
        label: "Command palette",
        category: "View",
        default_key: "ctrl-k",
        context: "Workspace",
    },
    KeybindSpec {
        id: "settings",
        label: "Open Settings",
        category: "View",
        default_key: "ctrl-,",
        context: "Workspace",
    },
    KeybindSpec {
        id: "sync",
        label: "Sync mail now",
        category: "View",
        default_key: "ctrl-r",
        context: "Workspace",
    },
    KeybindSpec {
        id: "layout",
        label: "Cycle split layout",
        category: "View",
        default_key: "f8",
        context: "Workspace",
    },
    KeybindSpec {
        id: "reader-mode",
        label: "Cycle reader mode",
        category: "View",
        default_key: "v",
        context: "Workspace && !Input",
    },
    KeybindSpec {
        id: "toggle-nav",
        label: "Toggle sidebar rail",
        category: "View",
        default_key: "ctrl-b",
        context: "Workspace",
    },
    KeybindSpec {
        id: "shortcuts",
        label: "Keyboard shortcuts help",
        category: "View",
        default_key: "?",
        context: "Workspace && !Input",
    },
];

thread_local! {
    static PREVIOUS_CUSTOM_KEYS: RefCell<Vec<(String, &'static str)>> = const { RefCell::new(Vec::new()) };
}

fn action_for_id(id: &str) -> Option<Box<dyn Action>> {
    Some(match id {
        "compose" => Box::new(Compose),
        "reply" => Box::new(Reply),
        "reply-all" => Box::new(ReplyAll),
        "forward" => Box::new(Forward),
        "archive" => Box::new(Archive),
        "trash" => Box::new(Trash),
        "star" => Box::new(ToggleStar),
        "pin" => Box::new(TogglePin),
        "read" => Box::new(ToggleRead),
        "undo" => Box::new(Undo),
        "unsubscribe" => Box::new(Unsubscribe),
        "select-all" => Box::new(SelectAll),
        "screener-allow" => Box::new(ScreenerAllow),
        "screener-block" => Box::new(ScreenerBlock),
        "next-thread" => Box::new(NextThread),
        "prev-thread" => Box::new(PrevThread),
        "focus-search" => Box::new(FocusSearch),
        "palette" => Box::new(OpenPalette),
        "settings" => Box::new(OpenSettings),
        "sync" => Box::new(SyncNow),
        "layout" => Box::new(CycleLayout),
        "reader-mode" => Box::new(CycleReaderMode),
        "toggle-nav" => Box::new(ToggleNav),
        "shortcuts" => Box::new(ToggleShortcuts),
        _ => return None,
    })
}

fn load_binding(
    cx: &App,
    key: &str,
    action: Box<dyn Action>,
    ctx: &'static str,
) -> Option<KeyBinding> {
    let pred = KeyBindingContextPredicate::parse(ctx).ok().map(Rc::new);
    KeyBinding::load(key, action, pred, false, None, cx).ok()
}

/// Bind (or live-rebind) all workspace shortcuts honoring `prefs.custom_keybinds`.
/// Safely masks superseded default/custom keys with `NoopShortcut` without touching
/// `gpui-kit` Input/Textarea bindings.
pub fn bind_shortcuts(cx: &mut App, prefs: &UserPrefs) {
    let mut bindings: Vec<KeyBinding> = Vec::with_capacity(KEYBIND_SPECS.len() * 2 + 8);

    // Mask any previously bound custom keys so old overrides stop firing immediately.
    PREVIOUS_CUSTOM_KEYS.with(|prev| {
        for (old_key, ctx) in prev.borrow_mut().drain(..) {
            if let Some(kb) = load_binding(cx, &old_key, Box::new(NoopShortcut), ctx) {
                bindings.push(kb);
            }
        }
    });

    // Always-present navigation & escape keys.
    bindings.extend([
        KeyBinding::new("down", NextThread, Some("Workspace && !Input")),
        KeyBinding::new("up", PrevThread, Some("Workspace && !Input")),
        KeyBinding::new("enter", OpenThread, Some("Workspace && !Input")),
        KeyBinding::new("backspace", BackToList, Some("Workspace && !Input")),
        KeyBinding::new("escape", Escape, Some("Workspace")),
    ]);

    let mut active_custom: Vec<(String, &'static str)> = Vec::new();
    for spec in KEYBIND_SPECS {
        let active_key = prefs
            .custom_keybinds
            .get(spec.id)
            .map(|s| s.trim())
            .filter(|s| !s.is_empty())
            .unwrap_or(spec.default_key);

        if !active_key.eq_ignore_ascii_case(spec.default_key) {
            bindings.push(KeyBinding::new(
                spec.default_key,
                NoopShortcut,
                Some(spec.context),
            ));
            active_custom.push((active_key.to_owned(), spec.context));
        }
        if let Some(action) = action_for_id(spec.id)
            && let Some(kb) = load_binding(cx, active_key, action, spec.context)
        {
            bindings.push(kb);
        }
    }

    PREVIOUS_CUSTOM_KEYS.with(|prev| {
        *prev.borrow_mut() = active_custom;
    });

    cx.bind_keys(bindings);
}

/// Convert a live GPUI `Keystroke` from Settings keybind capture into a canonical
/// GPUI key-binding string (e.g. `"ctrl-shift-a"`, `"e"`, `"f8"`). Returns `None` for
/// bare modifier presses.
pub fn format_keystroke_for_binding(ks: &Keystroke) -> Option<String> {
    let raw = ks.key.trim().to_ascii_lowercase();
    if raw.is_empty()
        || matches!(
            raw.as_str(),
            "control" | "ctrl" | "shift" | "alt" | "super" | "meta" | "cmd" | "win" | "capslock"
        )
    {
        return None;
    }
    let mut parts: Vec<String> = Vec::with_capacity(4);
    if ks.modifiers.control {
        parts.push("ctrl".to_owned());
    }
    if ks.modifiers.alt {
        parts.push("alt".to_owned());
    }
    if ks.modifiers.platform {
        parts.push("cmd".to_owned());
    }
    // Only include `shift` explicitly when paired with another modifier or named key,
    // so shifted symbols like `?` or `#` stay natural.
    let is_single_symbol = raw.len() == 1 && !raw.chars().all(|c| c.is_ascii_alphanumeric());
    if ks.modifiers.shift && (!is_single_symbol || !parts.is_empty()) {
        parts.push("shift".to_owned());
    }
    parts.push(raw);
    Some(parts.join("-"))
}

/// Format a canonical binding string (`"ctrl-k"`, `"e"`) into a clean keycap label (`"Ctrl+K"`, `"E"`).
pub fn display_keystroke(binding: &str) -> String {
    binding
        .split('-')
        .filter(|s| !s.is_empty())
        .map(|part| match part.to_ascii_lowercase().as_str() {
            "ctrl" => "Ctrl".to_owned(),
            "alt" => "Alt".to_owned(),
            "shift" => "Shift".to_owned(),
            "cmd" | "super" => "Cmd".to_owned(),
            "escape" => "Esc".to_owned(),
            "backspace" => "Bksp".to_owned(),
            "enter" => "Enter".to_owned(),
            "space" => "Space".to_owned(),
            other if other.len() == 1 => other.to_ascii_uppercase(),
            other => {
                let mut chars = other.chars();
                match chars.next() {
                    Some(first) => format!("{}{}", first.to_ascii_uppercase(), chars.as_str()),
                    None => String::new(),
                }
            }
        })
        .collect::<Vec<_>>()
        .join("+")
}

/// Map a core DMARC authentication status onto the Spectrum 2 trust badge scale.
#[inline]
pub fn dmarc_to_trust(dmarc: DmarcStatus) -> TrustLevel {
    match dmarc {
        DmarcStatus::Pass => TrustLevel::Verified,
        DmarcStatus::Neutral => TrustLevel::Neutral,
        DmarcStatus::Fail => TrustLevel::Warning,
        DmarcStatus::Suspicious => TrustLevel::Suspicious,
    }
}

/// Open an external `http://`, `https://`, or `mailto:` URL in the OS handler.
pub fn open_external_url(url: &str) {
    let trimmed = url.trim();
    if !(trimmed.starts_with("https://")
        || trimmed.starts_with("http://")
        || trimmed.starts_with("mailto:"))
    {
        return;
    }

    #[cfg(target_os = "linux")]
    let _ = std::process::Command::new("xdg-open").arg(trimmed).spawn();
    #[cfg(target_os = "macos")]
    let _ = std::process::Command::new("open").arg(trimmed).spawn();
    #[cfg(target_os = "windows")]
    let _ = std::process::Command::new("cmd")
        .args(["/C", "start", "", trimmed])
        .spawn();
}

/// Format an attachment byte size into a compact human label.
pub fn format_bytes(bytes: usize) -> String {
    const KB: usize = 1024;
    const MB: usize = 1024 * 1024;
    if bytes >= MB {
        format!("{:.1} MB", bytes as f64 / MB as f64)
    } else if bytes >= KB {
        format!("{} KB", (bytes + KB / 2) / KB)
    } else {
        format!("{bytes} B")
    }
}
