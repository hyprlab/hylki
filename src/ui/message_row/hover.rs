//! A row's actions: the strip of buttons under its text or beside it, on
//! every row or the one under the pointer (Settings → Message List →
//! Actions).

use super::build::HOVER_REVEAL_MS;
use super::row::Row;
use super::shared::RowLook;
use super::{RowAction, RowData};
use crate::config::{ActionsPlace, HoverAction, RowActions};
use crate::i18n::i18n;
use adw::prelude::*;

/// The room between two buttons, and between a strip beside the text and
/// the rest of the row.
const BUTTON_GAP: i32 = 2;
const STRIP_GAP: i32 = 8;
/// A button of a single line's strip, as styles.css sizes it.
const LINE_BUTTON_PX: i32 = 24;
/// The most buttons side by side on a card: a narrow list has no room left
/// for the text beside more.
const CARD_ACROSS_MAX: usize = 4;

/// Whether `place` is the end the row starts from: the left, unless the
/// language runs the other way.
pub(crate) fn at_start(place: ActionsPlace) -> bool {
    let rtl = gtk::Widget::default_direction() == gtk::TextDirection::Rtl;
    (place == ActionsPlace::Left) != rtl
}

/// How many rows of buttons a strip has. Two beside a card, whose text is
/// tall enough for them, so they take half the width; a card without its
/// preview is not, and only stacks more than it has room for across when
/// its height may grow for them, which a hover's may not. `previewed`:
/// this message has a preview line to show, without which its card is two
/// lines tall whatever the setting.
fn strip_rows(look: &RowLook, buttons: usize, previewed: bool) -> usize {
    let tall = look.show_subject && look.preview_lines > 0 && previewed;
    let beside_card = look.row_actions.place != ActionsPlace::Under && !look.single_line;
    let short_max = if look.row_actions.on_hover {
        usize::MAX
    } else {
        CARD_ACROSS_MAX
    };
    if beside_card && buttons > if tall { 1 } else { short_max } {
        2
    } else {
        1
    }
}

/// What a single line's strip beside it takes, the gap to its columns
/// included.
pub(crate) fn line_strip_px(actions: &RowActions, in_drafts: bool) -> i32 {
    let n = actions.shown(in_drafts).len() as i32;
    if actions.place == ActionsPlace::Under || n == 0 {
        0
    } else {
        n * LINE_BUTTON_PX + (n - 1) * BUTTON_GAP + STRIP_GAP
    }
}

/// The room a single line keeps for buttons at its end: the same on every
/// row and over them in the headings. None for buttons that slide open
/// under the pointer: they push the text aside as they come.
pub(crate) fn line_actions_room(actions: &RowActions, in_drafts: bool) -> i32 {
    if actions.on_hover {
        0
    } else {
        line_strip_px(actions, in_drafts)
    }
}

impl Row {
    /// Show and hide the strip as the pointer comes and goes.
    pub(super) fn wire_hover(&self) {
        let motion = &self.w.hover_motion;
        let weak = self.me.clone();
        motion.connect_contains_pointer_notify(move |_| {
            if let Some(row) = weak.upgrade() {
                row.sync_hover_actions();
            }
        });
        self.w.host.add_controller(motion.clone());
        // Shut, the side strip leaves the row, so its spacing goes too, and
        // the row's height follows its text again.
        let lock = self.w.main_lock.clone();
        let bin = self.w.side_bin.clone();
        self.w
            .side_reveal
            .connect_child_revealed_notify(move |reveal| {
                if !reveal.reveals_child() && !reveal.is_child_revealed() {
                    bin.set_visible(false);
                    lock.unlock();
                }
            });
    }

    /// Show the strip while the pointer is on a row that has buttons, and
    /// not mid-drag or mid-swipe; or always, when the setting says so.
    pub(super) fn sync_hover_actions(&self) {
        let Some(shared) = self.shared() else { return };
        let (under, on_hover) = {
            let look = shared.look.borrow();
            let actions = &look.row_actions;
            (actions.place == ActionsPlace::Under, actions.on_hover)
        };
        let has_buttons = !self.w.hover_buttons.borrow().is_empty();
        let visible = has_buttons && (!on_hover || self.under_pointer());
        let w = &self.w;
        // Only a hover slides it open: rows that always show it would each
        // grow as they scroll into view.
        let ms = if on_hover { HOVER_REVEAL_MS } else { 0 };
        w.hover_reveal.set_transition_duration(ms);
        w.side_reveal.set_transition_duration(ms);
        w.hover_reveal.set_reveal_child(under && visible);
        let beside = !under && visible;
        if beside {
            // The text narrows as the strip comes; the rows under this one
            // must not move with it.
            if on_hover {
                w.main_lock.lock();
            }
            w.side_bin.set_visible(true);
        }
        w.side_bin.set_floating(on_hover);
        w.side_reveal.set_reveal_child(beside);
        w.hover_box.set_visible(has_buttons);
        w.hover_box.set_can_target(visible);
        set_class(&w.hover_box, "pinned", !on_hover);
    }

    /// Whether the pointer is on this row and neither dragging nor swiping
    /// it.
    fn under_pointer(&self) -> bool {
        let st = self.st.borrow();
        self.w.hover_motion.contains_pointer()
            && !st.dragging
            && !st.swipe_active
            && st.item.as_ref().is_some_and(|item| {
                let data = item.data();
                data.meta.revealed && data.meta.folded.is_none()
            })
    }

    /// Put the strip where the setting has it: under the text, or at either
    /// end of the row, in as many rows of buttons as fit beside the text.
    fn place_strip(&self, look: &RowLook, buttons: usize, previewed: bool) {
        let place = look.row_actions.place;
        let rows = strip_rows(look, buttons, previewed);
        let want = Some((place, rows, look.single_line));
        if self.w.hover_place.replace(want) == want {
            return;
        }
        let w = &self.w;
        let strip = &w.hover_box;
        let side = &w.side_reveal;
        let bin = &w.side_bin;
        w.hover_reveal.set_child(None::<&gtk::Widget>);
        side.set_child(None::<&gtk::Widget>);
        if bin.parent().is_some() {
            w.main.remove(bin);
        }
        let under = place == ActionsPlace::Under;
        if under {
            w.hover_reveal.set_child(Some(strip));
        } else {
            side.set_child(Some(strip));
            let start = at_start(place);
            // It opens from the row's edge toward the text.
            side.set_transition_type(if start {
                gtk::RevealerTransitionType::SlideRight
            } else {
                gtk::RevealerTransitionType::SlideLeft
            });
            if start {
                w.main.prepend(bin);
            } else {
                w.main.append(bin);
            }
        }
        strip.set_halign(if under {
            gtk::Align::End
        } else {
            gtk::Align::Center
        });
        strip.set_valign(gtk::Align::Center);
        set_class(strip, "beside", !under);
        set_class(strip, "one-line", !under && look.single_line);
        self.lay_buttons();
    }

    /// Lay the buttons out in the strip's rows, in reading order.
    fn lay_buttons(&self) {
        let strip = &self.w.hover_box;
        while let Some(child) = strip.first_child() {
            strip.remove(&child);
        }
        let buttons = self.w.hover_buttons.borrow();
        let rows = self.w.hover_place.get().map_or(1, |(_, rows, _)| rows);
        let across = buttons.len().div_ceil(rows).max(1);
        for (i, (_, button)) in buttons.iter().enumerate() {
            strip.attach(button, (i % across) as i32, (i / across) as i32, 1, 1);
        }
    }

    /// The strip's buttons for the list's setting, and the star's and the
    /// read toggle's state for this message.
    pub(super) fn refresh_hover(&self, data: &RowData, look: &RowLook) {
        let wanted = look.row_actions.shown(look.in_drafts);
        let same = self
            .w
            .hover_buttons
            .borrow()
            .iter()
            .map(|(a, _)| *a)
            .eq(wanted.iter().copied());
        if !same {
            self.build_hover_buttons(&wanted);
        }
        let msg = &data.msg;
        // As refresh_preview decides whether the card has its preview line.
        let preview = data.meta.preview.as_deref().unwrap_or(&msg.preview);
        let previewed = crate::models::preview_is_encrypted(preview)
            || !crate::models::preview_display(preview).trim().is_empty();
        self.place_strip(look, wanted.len(), previewed);
        let starred = msg.starred || data.meta.starred;
        let unread = msg.unread || data.meta.unread;
        for (action, button) in self.w.hover_buttons.borrow().iter() {
            match action {
                HoverAction::Star => {
                    set_icon(
                        button,
                        if starred {
                            "starred-symbolic"
                        } else {
                            "hylki-non-starred-symbolic"
                        },
                    );
                    button.set_tooltip_text(Some(&i18n(if starred {
                        "Remove Star"
                    } else {
                        "Star"
                    })));
                    if starred {
                        button.add_css_class("star-active");
                    } else {
                        button.remove_css_class("star-active");
                    }
                }
                HoverAction::ReadUnread => {
                    set_icon(
                        button,
                        if unread {
                            "hylki-mail-read-symbolic"
                        } else {
                            "mail-unread-symbolic"
                        },
                    );
                    button.set_tooltip_text(Some(&i18n(if unread {
                        "Mark as Read"
                    } else {
                        "Mark as Unread"
                    })));
                }
                HoverAction::Spam => {
                    // In Junk the way back is Not Spam (#168).
                    set_icon(
                        button,
                        if look.in_junk {
                            "mail-mark-notjunk-symbolic"
                        } else {
                            "mail-mark-junk-symbolic"
                        },
                    );
                    button.set_tooltip_text(Some(&i18n(if look.in_junk {
                        "Not Spam"
                    } else {
                        "Mark as Spam"
                    })));
                }
                _ => {}
            }
        }
        self.sync_hover_actions();
    }

    fn build_hover_buttons(&self, actions: &[HoverAction]) {
        let mut buttons = Vec::with_capacity(actions.len());
        for &action in actions {
            let button = gtk::Button::from_icon_name(action.icon());
            button.add_css_class("flat");
            button.add_css_class("circular");
            // A click acts on the row without taking the list's focus.
            button.set_focusable(false);
            button.set_focus_on_click(false);
            button.set_tooltip_text(Some(&i18n(action.label())));
            let weak = self.me.clone();
            button.connect_clicked(move |_| {
                if let Some(row) = weak.upgrade() {
                    row.act_hover(action);
                }
            });
            buttons.push((action, button));
        }
        *self.w.hover_buttons.borrow_mut() = buttons;
        self.lay_buttons();
    }

    /// A strip button's action, as the row's menu would send it.
    fn act_hover(&self, action: HoverAction) {
        let in_junk = self
            .shared()
            .is_some_and(|shared| shared.look.borrow().in_junk);
        self.act(match action {
            HoverAction::Star => RowAction::ToggleStar,
            HoverAction::ReadUnread => RowAction::ToggleRead,
            HoverAction::Archive => RowAction::Archive,
            HoverAction::Delete => RowAction::Delete,
            HoverAction::Spam if in_junk => RowAction::NotSpam,
            HoverAction::Spam => RowAction::Spam,
            HoverAction::Reply => RowAction::Reply,
            HoverAction::ReplyAll => RowAction::ReplyAll,
            HoverAction::Forward => RowAction::Forward,
        });
    }
}

fn set_class(widget: &impl IsA<gtk::Widget>, class: &str, on: bool) {
    if on {
        widget.add_css_class(class);
    } else {
        widget.remove_css_class(class);
    }
}

/// Change a button's icon only when it differs: a row refreshes often.
fn set_icon(button: &gtk::Button, icon: &str) {
    if button.icon_name().as_deref() != Some(icon) {
        button.set_icon_name(icon);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn look(place: ActionsPlace, buttons: usize) -> RowLook {
        RowLook {
            row_actions: RowActions {
                on: true,
                buttons: HoverAction::ALL[..buttons].to_vec(),
                on_hover: false,
                place,
            },
            ..Default::default()
        }
    }

    #[test]
    fn buttons_stack_beside_a_card_that_is_tall_enough() {
        assert_eq!(strip_rows(&look(ActionsPlace::Under, 8), 8, true), 1);
        assert_eq!(strip_rows(&look(ActionsPlace::Right, 3), 3, true), 2);
        assert_eq!(strip_rows(&look(ActionsPlace::Right, 1), 1, true), 1);
        let mut short = look(ActionsPlace::Left, 8);
        short.preview_lines = 0;
        assert_eq!(strip_rows(&short, 3, true), 1);
        assert_eq!(strip_rows(&short, 8, true), 2);
        short.row_actions.on_hover = true;
        assert_eq!(strip_rows(&short, 8, true), 1);
        short.row_actions.on_hover = false;
        short.single_line = true;
        assert_eq!(strip_rows(&short, 8, true), 1);
    }

    #[test]
    fn a_card_without_a_preview_on_hover_keeps_one_row_of_buttons() {
        let mut hover = look(ActionsPlace::Right, 6);
        hover.row_actions.on_hover = true;
        assert_eq!(strip_rows(&hover, 6, true), 2);
        assert_eq!(strip_rows(&hover, 6, false), 1);
    }

    #[test]
    fn a_single_line_keeps_room_only_for_buttons_beside_it() {
        let room = |place, n| line_actions_room(&look(place, n).row_actions, false);
        assert_eq!(room(ActionsPlace::Under, 3), 0);
        assert_eq!(room(ActionsPlace::Right, 0), 0);
        assert_eq!(room(ActionsPlace::Right, 3), 84);
    }

    #[test]
    fn a_single_line_keeps_no_room_for_buttons_that_slide_open() {
        let mut actions = look(ActionsPlace::Left, 3).row_actions;
        actions.on_hover = true;
        assert_eq!(line_actions_room(&actions, false), 0);
        assert_eq!(line_strip_px(&actions, false), 84);
    }
}
