//! The row actions editor (Settings → Message List → Actions): a sample row
//! wearing its strip of buttons where the list puts it, where chips are
//! dropped to show them, and a pool of the actions not shown.

use super::chips::{dashed_zone, wire_drop, zone_column, zone_row, ChipZones};
use super::*;
use crate::config::{ActionsPlace, HoverAction, HOVER_ACTIONS_MAX};

/// The strip's size for an empty zone's gap: one button.
const BUTTON_PX: i32 = 28;

pub(super) struct HoverEditor {
    zones: ChipZones,
    /// The sample row, its circle and text, and the strip's line, which
    /// goes under those or at either end of them.
    row: gtk::Box,
    main: gtk::Box,
    line: gtk::Box,
    strip: ChipFlow,
}

impl HoverEditor {
    /// The sample row and the pool, as rows of `group`'s card under its
    /// switches, greyed out with `follow` while the actions are off.
    pub(super) fn build(
        group: &adw::PreferencesGroup,
        follow: &impl IsA<gtk::Widget>,
        sender: &ComponentSender<Preferences>,
    ) -> Self {
        let add = |column: &gtk::Box| {
            let row = zone_row(column);
            follow
                .bind_property("sensitive", &row, "sensitive")
                .sync_create()
                .build();
            group.add(&row);
        };

        let input = sender.input_sender().clone();
        let on_drop = move |key: String, zone: usize, index: usize| {
            let _ = input.send(PrefInput::HoverDrop {
                key,
                shown: zone == 0,
                index,
            });
            true
        };
        let has_room = |zone: usize, flow: &ChipFlow| zone == 1 || shown(flow) < HOVER_ACTIONS_MAX;

        // The preview: a row as the list draws it under the pointer, its
        // strip the drop zone. The whole row takes the drop, so the chip
        // need not land on the strip itself.
        let column = zone_column(
            &i18n("Preview"),
            &i18n_f(
                "Drop actions on the row · up to {n}",
                &[("n", &HOVER_ACTIONS_MAX.to_string())],
            ),
        );
        let (row, main) = sample_row();
        // The strip keeps its own sizes: its chips are buttons, not the
        // pool's labelled chips.
        let strip = ChipFlow::new(
            Rc::new(std::cell::Cell::new((BUTTON_PX, BUTTON_PX))),
            Rc::new(std::cell::Cell::new((0, 0))),
        );
        strip.add_css_class("hover-preview-strip");
        strip.set_halign(gtk::Align::End);
        let empty = gtk::Label::new(Some(&i18n("Drop actions here")));
        empty.add_css_class("dim-label");
        empty.add_css_class("caption");
        empty.set_can_target(false);
        let line = gtk::Box::new(gtk::Orientation::Horizontal, 6);
        line.add_css_class("row-hover-actions");
        line.append(&empty);
        line.append(&strip);
        row.append(&line);
        column.append(&row);
        add(&column);
        wire_drop(
            row.upcast_ref(),
            &strip,
            strip.upcast_ref(),
            &empty,
            0,
            has_room,
            on_drop.clone(),
        );

        // The pool. A chip's drag writes its size for the pool's gap; the
        // strip's chips leave it alone.
        let drag_size = Rc::new(std::cell::Cell::new((0, 0)));
        let column = zone_column(&i18n("Not shown"), &i18n("Drop an action here to hide it"));
        let pool = ChipFlow::new(Rc::new(std::cell::Cell::new((0, 0))), drag_size.clone());
        let (overlay, frame, pool_empty) = dashed_zone(&pool);
        column.append(&overlay);
        add(&column);
        wire_drop(&frame, &pool, &frame, &pool_empty, 1, has_room, on_drop);

        HoverEditor {
            row,
            main,
            line,
            strip: strip.clone(),
            zones: ChipZones {
                zones: vec![(strip, empty), (pool, pool_empty)],
                drag_size,
                icon_only: vec![0],
            },
        }
    }

    /// Put the strip where the list's rows have it: beside the text in two
    /// rows, as on a card.
    fn place(&self, place: ActionsPlace) {
        if let Some(from) = self.line.parent().and_downcast::<gtk::Box>() {
            from.remove(&self.line);
        }
        let under = place == ActionsPlace::Under;
        self.line.set_halign(if under {
            gtk::Align::End
        } else {
            gtk::Align::Center
        });
        self.line.set_valign(gtk::Align::Center);
        if under {
            self.line.remove_css_class("beside");
            self.row.append(&self.line);
        } else {
            self.line.add_css_class("beside");
            if crate::ui::message_row::at_start(place) {
                self.main.prepend(&self.line);
            } else {
                self.main.append(&self.line);
            }
        }
        self.strip.set_rows(if under { 1 } else { 2 });
    }
}

/// How many chips a zone shows, the one being dragged out of it not
/// counted, so moving within a full strip still works.
fn shown(flow: &ChipFlow) -> usize {
    let mut n = 0;
    let mut child = flow.first_child();
    while let Some(c) = child {
        if c.is_visible() {
            n += 1;
        }
        child = c.next_sibling();
    }
    n
}

/// A message row, as the list draws one under the pointer: a circle, the
/// sender and the time, a subject and a line of text. Also the box those are
/// in, side by side.
fn sample_row() -> (gtk::Box, gtk::Box) {
    let row = gtk::Box::new(gtk::Orientation::Vertical, 0);
    row.add_css_class("hover-preview");
    let main = gtk::Box::new(gtk::Orientation::Horizontal, 8);
    let avatar = adw::Avatar::new(38, Some("Ada Lovelace"), true);
    avatar.set_valign(gtk::Align::Center);
    main.append(&avatar);
    let text = gtk::Box::new(gtk::Orientation::Vertical, 2);
    text.set_hexpand(true);
    let top = gtk::Box::new(gtk::Orientation::Horizontal, 6);
    let name = gtk::Label::new(Some("Ada Lovelace"));
    name.set_xalign(0.0);
    name.set_hexpand(true);
    name.set_ellipsize(gtk::pango::EllipsizeMode::End);
    name.add_css_class("message-sender");
    top.append(&name);
    let date = gtk::Label::new(Some(&crate::datefmt::time(crate::datefmt::now())));
    date.add_css_class("message-date");
    top.append(&date);
    text.append(&top);
    let subject = gtk::Label::new(Some(&i18n("Lunch on Friday?")));
    subject.set_xalign(0.0);
    subject.set_ellipsize(gtk::pango::EllipsizeMode::End);
    subject.add_css_class("message-subject");
    text.append(&subject);
    let preview = gtk::Label::new(Some(&i18n(
        "Are you free at noon? There is a new place by the station.",
    )));
    preview.set_xalign(0.0);
    preview.set_ellipsize(gtk::pango::EllipsizeMode::End);
    preview.add_css_class("message-preview");
    text.append(&preview);
    main.append(&text);
    row.append(&main);
    (row, main)
}

impl Preferences {
    /// Refill the editor from the actions being edited.
    pub(super) fn rebuild_hover_chips(&self) {
        let Some(editor) = &self.hover_editor else {
            return;
        };
        editor.place(self.row_actions.place);
        let chip = |a: &HoverAction| (a.key(), a.icon(), a.label());
        let shown: Vec<_> = self.row_actions.buttons.iter().map(chip).collect();
        let hidden: Vec<_> = HoverAction::ALL
            .iter()
            .filter(|a| !self.row_actions.buttons.contains(a))
            .map(chip)
            .collect();
        editor.zones.fill(0, &shown);
        editor.zones.fill(1, &hidden);
    }

    pub(super) fn send_row_actions(&self, sender: &ComponentSender<Self>) {
        let _ = sender.output(PrefOutput::SetRowActions(self.row_actions.clone()));
    }

    pub(super) fn on_change_actions_place(&mut self, at: u32, sender: ComponentSender<Self>) {
        let Some(place) = ActionsPlace::ALL.get(at as usize) else {
            return;
        };
        if self.row_actions.place != *place {
            self.row_actions.place = *place;
            self.rebuild_hover_chips();
            self.send_row_actions(&sender);
        }
    }

    pub(super) fn on_hover_drop(
        &mut self,
        key: String,
        shown: bool,
        index: usize,
        sender: ComponentSender<Self>,
    ) {
        let Some(action) = HoverAction::from_key(&key) else {
            return;
        };
        // The slot counts the chips still on screen, the dragged one
        // hidden: the same list with it taken out.
        let mut actions = self.row_actions.buttons.clone();
        actions.retain(|a| *a != action);
        if shown {
            if actions.len() >= HOVER_ACTIONS_MAX {
                return;
            }
            actions.insert(index.min(actions.len()), action);
        }
        self.row_actions.buttons = actions;
        self.rebuild_hover_chips();
        self.send_row_actions(&sender);
    }

    pub(super) fn on_hover_restore(&mut self, sender: ComponentSender<Self>) {
        let default = HoverAction::DEFAULT.to_vec();
        if self.row_actions.buttons != default {
            self.row_actions.buttons = default;
            self.rebuild_hover_chips();
            self.send_row_actions(&sender);
        }
    }
}
