//! The pop-out's keyboard: the same accelerators and single keys as the
//! main window, read through the same maps.

use super::types::{MessageWindowInput, MessageWindowOutput};
use super::{MessageWindow, Place};
use crate::ui::keymap::{held_shortcut_anywhere, Command, Shortcut};
use crate::ui::message_view::MessageViewInput;
use relm4::prelude::*;
use std::cell::Cell;
use std::rc::Rc;

impl MessageWindow {
    /// A single-key shortcut (#392). The window does what concerns its own
    /// message and reader, as its toolbar does; the rest goes to the app.
    pub(super) fn run_key(&mut self, action: Shortcut, sender: &ComponentSender<Self>) {
        let conversation = self.thread.len() > 1;
        let input = |msg| sender.input_sender().emit(msg);
        match action {
            Shortcut::BackToList => self.place.close(),
            Shortcut::OpenMessage => self.view.emit(MessageViewInput::FocusBody),
            Shortcut::NextInThread if conversation => self.view.emit(MessageViewInput::StepCard(1)),
            Shortcut::PrevInThread if conversation => {
                self.view.emit(MessageViewInput::StepCard(-1))
            }
            Shortcut::FoldAll(folded) => self.view.emit(MessageViewInput::FoldAll(folded)),
            Shortcut::Star => input(MessageWindowInput::ToggleStar),
            Shortcut::ToggleRead => input(MessageWindowInput::ToggleRead),
            Shortcut::Delete => input(MessageWindowInput::Delete),
            Shortcut::Spam => input(MessageWindowInput::Spam),
            Shortcut::MoveTo => input(MessageWindowInput::MoveTo),
            Shortcut::Snooze => input(MessageWindowInput::SnoozeMenu),
            Shortcut::Label => input(MessageWindowInput::TagMenu),
            Shortcut::Tag(n) => {
                if let Some(tag) = self.tags.get(usize::from(n).saturating_sub(1)) {
                    let _ = sender.output(MessageWindowOutput::SetTag {
                        message: Box::new(self.msg.clone()),
                        keyword: tag.keyword.clone(),
                        add: !self.msg.has_tag(tag),
                    });
                }
            }
            Shortcut::ClearTags => {
                for tag in self.tags.iter().filter(|t| self.msg.has_tag(t)) {
                    let _ = sender.output(MessageWindowOutput::SetTag {
                        message: Box::new(self.msg.clone()),
                        keyword: tag.keyword.clone(),
                        add: false,
                    });
                }
            }
            Shortcut::Reply
            | Shortcut::ReplyAll
            | Shortcut::Forward
            | Shortcut::InWindow(_)
            | Shortcut::Compose
            | Shortcut::Undo
            | Shortcut::Shortcuts
            | Shortcut::Refresh
            | Shortcut::DeleteForever
            | Shortcut::MarkRead(_)
            | Shortcut::MarkUnreadFrom
            | Shortcut::Archive
            | Shortcut::ArchiveAndStep(_) => {
                let _ = sender.output(MessageWindowOutput::Shortcut {
                    action,
                    message: Box::new(self.msg.clone()),
                    thread: self.thread.clone(),
                });
                // The conversation has left this folder, or, with Gmail's
                // keys, been put back unread: the window has done its job,
                // as a conversation closes in the main window.
                let unread = matches!(action, Shortcut::MarkRead(false) | Shortcut::MarkUnreadFrom);
                if matches!(action, Shortcut::Archive | Shortcut::ArchiveAndStep(_))
                    || (unread && self.gmail_keys.get())
                {
                    self.place.close();
                }
            }
            Shortcut::Run(Command::Print) => input(MessageWindowInput::Print),
            Shortcut::Run(Command::PrintPreview) => input(MessageWindowInput::PrintPreview),
            Shortcut::Run(Command::PlainText) => input(MessageWindowInput::TogglePlainText),
            Shortcut::Run(Command::RemoteContent) => input(MessageWindowInput::LoadRemoteContent),
            // The list's keys, and Gmail's g and * sequences, have nothing
            // to act on in a window of one conversation.
            _ => {}
        }
    }
}
/// The window's own actions that a message's window has too.
fn runs_here(action: Shortcut) -> bool {
    matches!(
        action,
        Shortcut::Run(
            Command::Print | Command::PrintPreview | Command::PlainText | Command::RemoteContent
        )
    )
}

/// The actions with a single key that act on the message of the window. The
/// rest is the list's, or an accelerator of the application's own.
fn acts_here(action: Shortcut) -> bool {
    !matches!(
        action,
        Shortcut::Run(_)
            | Shortcut::RecentlyRead
            | Shortcut::Refresh
            | Shortcut::NextMessage
            | Shortcut::PrevMessage
            | Shortcut::MoveCursor(_)
            | Shortcut::OpenCursor
            | Shortcut::ToggleSelect
            | Shortcut::OpenConversations(_)
    )
}

/// Ctrl+P prints, Ctrl+F finds, Ctrl+Shift+T shows a message's other
/// version (#747) and Ctrl+I loads remote content (#785), matching the main
/// window. This
/// window has no menu bar to hang an action off, so the accelerators
/// are wired directly. The single keys are the main window's too
/// (#392), read through the same maps, so the two cannot drift.
pub(super) fn key_controller(
    sender: &ComponentSender<MessageWindow>,
    place: &Place,
    single_key: Rc<Cell<bool>>,
    gmail: Rc<Cell<bool>>,
) -> gtk::EventControllerKey {
    let keys = gtk::EventControllerKey::new();
    let s = sender.clone();
    let place = place.clone();
    // When Gmail's g or * came: the key after it names a folder or a
    // selection in the main window, and is no action here.
    let sequence: std::rc::Rc<std::cell::Cell<Option<std::time::Instant>>> = Default::default();
    keys.connect_key_pressed(move |_, keyval, _, state| {
        use gtk::gdk::Key;
        // In a shared window the keys are for the message on show.
        if !place.is_shown() {
            return gtk::glib::Propagation::Proceed;
        }
        let window = place.window();
        let keyval = crate::ui::keymap::without_caps_lock(keyval, state);
        let key = |action| {
            s.input_sender().emit(MessageWindowInput::Key(action));
            gtk::glib::Propagation::Stop
        };
        let shift = state.contains(gtk::gdk::ModifierType::SHIFT_MASK);
        let ctrl = state.contains(gtk::gdk::ModifierType::CONTROL_MASK);
        let typing = crate::ui::keymap::focus_is_text(window);
        if ctrl && keyval == Key::z && !shift && !typing {
            return key(Shortcut::Undo);
        }
        match held_shortcut_anywhere(keyval, state) {
            Some(Shortcut::Search) => {
                s.input_sender().emit(MessageWindowInput::Find);
                return gtk::glib::Propagation::Stop;
            }
            Some(action) if runs_here(action) || (!typing && acts_here(action)) => {
                return key(action);
            }
            _ => {}
        }
        if ctrl || state.contains(gtk::gdk::ModifierType::ALT_MASK) || typing {
            return gtk::glib::Propagation::Proceed;
        }
        // Escape closes the window, as it backs out of a message in
        // the main one, with or without the single keys.
        if keyval == Key::Escape {
            return key(Shortcut::BackToList);
        }
        // Delete and Shift+Delete too, as in the list (#486).
        if matches!(keyval, Key::Delete | Key::KP_Delete) {
            return key(if shift {
                Shortcut::DeleteForever
            } else {
                Shortcut::Delete
            });
        }
        if !single_key.get() || matches!(keyval, Key::Shift_L | Key::Shift_R) {
            return gtk::glib::Propagation::Proceed;
        }
        if crate::ui::keymap::focus_takes_keys(window) && crate::ui::keymap::reader_keeps(keyval) {
            return gtk::glib::Propagation::Proceed;
        }
        if gmail.get() {
            let after = sequence
                .take()
                .is_some_and(|at| at.elapsed() < std::time::Duration::from_millis(1500));
            if after {
                return gtk::glib::Propagation::Stop;
            }
            if matches!(keyval, Key::g | Key::asterisk) {
                sequence.set(Some(std::time::Instant::now()));
                return gtk::glib::Propagation::Stop;
            }
        }
        let action = if gmail.get() {
            crate::ui::keymap::gmail_shortcut_for(keyval, shift)
        } else {
            crate::ui::keymap::shortcut_for(keyval, shift)
        };
        match action {
            Some(action) => key(action),
            None => gtk::glib::Propagation::Proceed,
        }
    });
    keys
}
