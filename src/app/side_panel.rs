//! The panel on the window's right: the calendar's day panel (#715) or the
//! task panel (#783), one at a time. Docked where the panes keep their floors
//! beside it, and floating over them in a narrower window.

use relm4::prelude::*;

use crate::calendar::prefs::{CalendarPrefs, SidePanel};
use crate::ui::calendar_page::{CalendarInput, TaskAct};
use crate::ui::task_panel::{TaskInput, TaskOutput};

use super::model::AppModel;
use super::msg::AppMsg;

/// Both panels in their frame, for the window's right.
pub(super) fn build(day: &gtk::Widget, tasks: &gtk::Widget) -> (gtk::Box, gtk::Stack) {
    let stack = gtk::Stack::new();
    // As wide as the panel on screen: the task panel is filled while the
    // day panel shows when the calendar shows tasks (#783), and its rows
    // would hold the day panel to their width.
    stack.set_hhomogeneous(false);
    stack.add_named(day, Some("day"));
    stack.add_named(tasks, Some("tasks"));
    (crate::ui::side_panel::frame(&stack), stack)
}

impl AppModel {
    /// The panel on screen: the one asked for, by the setting where it docks
    /// and for now where it floats, with the calendar switched on and not in
    /// the phone layout. The day panel never shows over the calendar itself.
    pub(super) fn side_panel_shown(&self) -> Option<SidePanel> {
        let wanted = if self.side_panel_float {
            self.side_panel_peek
        } else {
            self.side_panel
        };
        wanted.filter(|p| {
            self.show_calendar && !self.phone.on && !(self.showing_calendar && *p == SidePanel::Day)
        })
    }

    /// Fill the panel that just came on screen.
    pub(super) fn fill_side_panel(&self) {
        match self.side_panel_shown() {
            Some(SidePanel::Day) => self.calendar_page.emit(CalendarInput::PanelShown),
            Some(SidePanel::Tasks) => self
                .task_panel
                .emit(TaskInput::Shown(self.calendar_account_names())),
            None => {}
        }
    }

    /// After every update: the panel's page, its button over the calendar,
    /// and the window's controls, which go to the rightmost pane. The mail
    /// panes' headers follow by their own watches.
    pub(super) fn sync_side_panel(&self) {
        let shown = self.side_panel_shown();
        if self.side_panel_synced.get() == Some(shown) {
            return;
        }
        self.side_panel_synced.set(Some(shown));
        // Going away, it slides out as it was.
        if let (Some(p), Some(stack)) = (shown, self.side_panel_stack.get()) {
            stack.set_visible_child_name(match p {
                SidePanel::Day => "day",
                SidePanel::Tasks => "tasks",
            });
        }
        self.calendar_page
            .model()
            .set_tasks_shown(shown == Some(SidePanel::Tasks));
        let on = shown.is_some();
        self.calendar_page.model().set_panel_controls(on);
        self.task_panel.model().set_controls(on);
        for h in self.controls_headers.get().into_iter().flatten() {
            h.set_show_end_title_buttons(!on);
        }
    }

    /// Show `panel`, or put it away if it is the one showing.
    fn toggle_side_panel(&mut self, panel: SidePanel) {
        if !self.show_calendar {
            return;
        }
        let slot = if self.side_panel_float {
            &mut self.side_panel_peek
        } else {
            &mut self.side_panel
        };
        *slot = Some(panel).filter(|p| *slot != Some(*p));
        if !self.side_panel_float {
            let docked = self.side_panel;
            CalendarPrefs::update(|p| p.set_side_panel(docked));
        }
        self.fill_side_panel();
    }

    /// The messages the router sends here (see `AppModel::route`).
    pub(super) fn on_side_panel(&mut self, msg: AppMsg) {
        match msg {
            AppMsg::ToggleDayPanel => self.toggle_side_panel(SidePanel::Day),
            AppMsg::ToggleTaskPanel => self.toggle_side_panel(SidePanel::Tasks),
            AppMsg::SidePanelFloat(float) => {
                if self.side_panel_float != float {
                    let was = self.side_panel_shown();
                    self.side_panel_float = float;
                    // A narrowed window puts the docked panel away, and a
                    // widened one gives the setting back, as the sidebar
                    // goes to its rail and back.
                    self.side_panel_peek = None;
                    if self.side_panel_shown() != was {
                        self.fill_side_panel();
                    }
                }
            }
            AppMsg::SidePanelDismissed => {
                if self.side_panel_float {
                    self.side_panel_peek = None;
                }
            }
            AppMsg::Tasks(TaskOutput::Error(text)) => self.notice_error(text),
            AppMsg::Tasks(TaskOutput::ListsRenamed) => self.calendar_accounts_changed(),
            AppMsg::Tasks(TaskOutput::Feed(feed)) => self.calendar_page.emit(CalendarInput::Tasks(feed)),
            AppMsg::Tasks(TaskOutput::Toast { text, undo }) => {
                self.calendar_page.emit(CalendarInput::TaskToast(text, undo));
            }
            _ => unreachable!("not routed to on_side_panel"),
        }
    }

    /// What the calendar asks done to a task it shows: the task panel does
    /// it, which reads and writes the tasks for both (#783).
    pub(super) fn on_calendar_task(&self, act: TaskAct) {
        let msg = match act {
            TaskAct::Want(on) => TaskInput::Feed(on, self.calendar_account_names()),
            TaskAct::Done(key, done) => TaskInput::SetDone(key, done),
            TaskAct::Open(key) => TaskInput::Open(key),
            TaskAct::Move(key, to) => TaskInput::MoveTo(key, to),
            TaskAct::Due(key, day) => TaskInput::Due(key, day),
            TaskAct::Delete(key) => TaskInput::Delete(key),
            TaskAct::New(day) => TaskInput::NewOn(day),
            TaskAct::Undo => TaskInput::Undo,
        };
        self.task_panel.emit(msg);
    }
}
