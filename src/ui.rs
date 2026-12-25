//! Every window, page and widget below the root component: the reader, the
//! message list, the composer, settings, the sidebar, contacts, the gallery,
//! and the small widgets they share.

pub(crate) mod accounts;
pub(crate) mod attachment_drawer;
pub(crate) mod attachment_io;
pub(crate) mod attachments_gallery;
pub(crate) mod cache_unlock;
mod calendar_alias;
pub(crate) mod calendar_item;
pub(crate) mod calendar_page;
pub(crate) mod calendar_settings;
pub(crate) mod calendar_twins;
pub(crate) mod carry_over;
mod chip_flow;
mod cloud_accounts;
pub(crate) mod code_copied;
mod column_bin;
pub(crate) mod command_palette;
pub(crate) mod compose;
pub(crate) mod contact_from_mail;
pub(crate) mod contact_import;
mod contact_sources;
mod contact_tree;
pub(crate) mod contacts_browser;
pub(crate) mod contacts_page;
pub(crate) mod context_menu;
pub(crate) mod cover_slot;
pub(crate) mod dialog;
pub(crate) mod drag_card;
pub(crate) mod drop_zones;
pub(crate) mod emoji;
pub(crate) mod file_list;
pub(crate) mod find_bar;
mod fade_label;
pub(crate) mod flat_calendar;
pub(crate) mod folder_mark;
pub(crate) mod folder_picker;
pub(crate) mod grab_pill;
mod icon_picker;
pub(crate) mod initials;
pub(crate) mod keymap;
pub(crate) mod later;
pub(crate) mod launch;
pub(crate) mod lightbox;
pub(crate) mod holo;
pub(crate) mod mail_import;
pub(crate) mod merge_dialog;
pub(crate) mod message_actions;
pub(crate) mod message_list;
pub(crate) mod message_row;
pub(crate) mod message_view;
pub(crate) mod message_window;
pub(crate) mod notifications;
pub(crate) mod passphrase;
pub(crate) mod pgp_fingerprint;
pub(crate) mod plain_emoji;
mod pgp_keys;
pub(crate) mod preferences;
pub(crate) mod print_preview;
pub(crate) mod reader_swap;
mod recipient_row;
pub(crate) mod rich_editor;
pub(crate) mod send_morph;
mod sender_row;
pub(crate) mod showcase;
pub(crate) mod side_panel;
pub(crate) mod task_panel;
pub(crate) mod source_find;
pub(crate) mod sidebar;
pub(crate) mod symbol_chooser;
mod theme_picker;
pub(crate) mod thumbnails;
pub(crate) mod toast_countdown;
mod tool_flow;
mod translation_page;
mod web_signin;
pub(crate) mod welcome;

/// How long Focus Mode's parts take to slide and fade away (and back), in
/// milliseconds: the reader toolbar, the list header, the sidebar's
/// accounts and the list's avatars all move on this one clock.
pub(crate) const FOCUS_ANIM_MS: u32 = 320;

/// Refresh's tooltip: what it does, and while the network is down, why it
/// is orange.
pub(crate) fn refresh_tip(offline: bool) -> String {
    if offline {
        crate::i18n::i18n(
            "Offline: there is no network connection. Mail syncs again once the network is back. Click to try now, or long-press for the status bar.",
        )
    } else {
        crate::i18n::i18n("Refresh, or long-press for the status bar")
    }
}

/// Give a Refresh button its face for the network's state: orange, with a
/// tooltip that says why, while the network is down (#442). The header's, the
/// peek's and the rail's buttons all wear it.
pub(crate) fn show_refresh_offline(button: &gtk::Button, offline: bool) {
    use gtk::prelude::*;
    button.set_tooltip_text(Some(&refresh_tip(offline)));
    if offline {
        button.add_css_class("refresh-offline");
    } else {
        button.remove_css_class("refresh-offline");
    }
}

/// Ctrl+W for a window of its own (Settings, a message, a composer). The
/// application's Ctrl+W reaches only windows added to it, and these are not:
/// added, they would take the main window's other keys too (zoom, Focus
/// Mode). Capture phase, so a web view with the focus cannot swallow it; it
/// runs the window's close, as its titlebar button does.
pub(crate) fn close_key() -> gtk::ShortcutController {
    use gtk::prelude::*;
    let shortcuts = gtk::ShortcutController::new();
    shortcuts.set_scope(gtk::ShortcutScope::Global);
    shortcuts.set_propagation_phase(gtk::PropagationPhase::Capture);
    shortcuts.add_shortcut(gtk::Shortcut::new(
        gtk::ShortcutTrigger::parse_string("<Control>w"),
        Some(gtk::NamedAction::new("window.close")),
    ));
    shortcuts
}

/// Run `close` when `entry` lost focus, was left empty, and focus did not
/// move to another widget of its own row (the scope dropdown, a button, the
/// popover a dropdown opens). The check waits for an idle turn because the
/// new focus widget is not set yet while the leave event runs.
pub(crate) fn close_if_focus_left_row(entry: &gtk::SearchEntry, close: impl Fn() + 'static) {
    use gtk::prelude::*;
    if !entry.text().trim().is_empty() {
        return;
    }
    let entry = entry.clone();
    gtk::glib::idle_add_local_once(move || {
        let Some(row) = entry.parent() else { return };
        let Some(root) = entry.root() else { return };
        let focus = root.focus();
        let entry_widget: &gtk::Widget = entry.upcast_ref();
        let in_row = focus.is_some_and(|f| f != *entry_widget && (f == row || f.is_ancestor(&row)));
        if !in_row {
            close();
        }
    });
}

/// A style provider for the whole display that is loaded only when what it
/// holds changes. Loading one restyles every widget in every window, the
/// message list's rows included, and with hundreds of rows that takes longer
/// than the work the reload was for (#323).
pub(crate) struct DisplayCss {
    provider: gtk::CssProvider,
    css: std::cell::RefCell<String>,
}

impl DisplayCss {
    pub(crate) fn new() -> Self {
        let provider = gtk::CssProvider::new();
        if let Some(display) = gtk::gdk::Display::default() {
            gtk::style_context_add_provider_for_display(
                &display,
                &provider,
                gtk::STYLE_PROVIDER_PRIORITY_APPLICATION,
            );
        }
        DisplayCss {
            provider,
            css: Default::default(),
        }
    }

    pub(crate) fn load(&self, css: String) {
        if *self.css.borrow() != css {
            self.provider.load_from_string(&css);
            *self.css.borrow_mut() = css;
        }
    }
}

/// Ctrl + scroll wheel as zoom, the way browsers have it: `step` gets 1 for
/// a step in (wheel up) and -1 for a step out. Without Ctrl, or while
/// `zooms` says no, the scroll goes on to the page. Capture phase, so a
/// WebView underneath never scrolls the same notch it zooms.
///
/// A touchpad reports pixels in small bites, so those add up to a step
/// rather than each being one: otherwise a short swipe ran the whole scale.
fn ctrl_scroll_zoom(
    zooms: impl Fn() -> bool + 'static,
    step: impl Fn(i8) + 'static,
) -> gtk::EventControllerScroll {
    use gtk::prelude::*;
    let scroll = gtk::EventControllerScroll::new(gtk::EventControllerScrollFlags::VERTICAL);
    scroll.set_propagation_phase(gtk::PropagationPhase::Capture);
    let pending = std::rc::Rc::new(std::cell::Cell::new(0.0f64));
    let p = pending.clone();
    scroll.connect_scroll_begin(move |_| p.set(0.0));
    scroll.connect_scroll(move |c, _, dy| {
        if !c
            .current_event_state()
            .contains(gtk::gdk::ModifierType::CONTROL_MASK)
            || !zooms()
        {
            pending.set(0.0);
            return gtk::glib::Propagation::Proceed;
        }
        let per_step = match c.unit() {
            gtk::gdk::ScrollUnit::Wheel => 1.0,
            _ => 40.0,
        };
        let mut sum = pending.get();
        // Turning back starts afresh rather than first undoing what was owed.
        if sum * dy < 0.0 {
            sum = 0.0;
        }
        sum += dy;
        while sum.abs() >= per_step {
            step(if sum < 0.0 { 1 } else { -1 });
            sum -= per_step.copysign(sum);
        }
        pending.set(sum);
        gtk::glib::Propagation::Stop
    });
    scroll
}

/// Whether Shift was held at the last press on `widget`, for a handler that
/// is told of a click but not with which keys. To be taken: a click by the
/// keyboard has no press.
pub(crate) fn shift_presses(widget: &impl gtk::prelude::IsA<gtk::Widget>) -> std::rc::Rc<std::cell::Cell<bool>> {
    use gtk::prelude::*;
    let shift = std::rc::Rc::new(std::cell::Cell::new(false));
    let press = gtk::GestureClick::new();
    press.set_propagation_phase(gtk::PropagationPhase::Capture);
    let held = shift.clone();
    press.connect_pressed(move |press, _, _, _| {
        held.set(press.current_event_state().contains(gtk::gdk::ModifierType::SHIFT_MASK));
    });
    widget.add_controller(press);
    shift
}

/// Whether a menu (any popover) under `widget` is showing.
pub(crate) fn has_open_popover(widget: &gtk::Widget) -> bool {
    use gtk::prelude::*;
    let mut child = widget.first_child();
    while let Some(c) = child {
        if (c.is::<gtk::Popover>() && c.is_visible()) || has_open_popover(&c) {
            return true;
        }
        child = c.next_sibling();
    }
    false
}
