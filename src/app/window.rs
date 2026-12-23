//! The main window: its size and breakpoints, and the app and window actions.

use adw::prelude::*;
use relm4::actions::{AccelsPlus, ActionGroupName, RelmAction, RelmActionGroup};
use relm4::prelude::*;

use crate::config;

use super::accounts::finish_keyring_writes;
use super::model::AppModel;
use super::msg::AppMsg;
use super::{
    AboutAction, AccountsAction, AppModelWidgets, ConsoleAction, FindAction, FullscreenAction,
    ImportMailAction, OpenFileAction, PreferencesAction, PrintAction, PrintPreviewAction,
    RedoAction, ShortcutsAction, StatusBarAction, UndoAction, UpdatesAction, WindowActionGroup,
};

/// Which saved size a window keeps: the main window's, or the one every
/// compose window opens at (#828).
#[derive(Clone, Copy)]
pub(super) enum Geometry {
    Main,
    Compose,
}

impl Geometry {
    pub(super) fn load(self) -> (i32, i32, bool) {
        match self {
            Self::Main => config::load_window_state(),
            Self::Compose => config::load_compose_window_state(),
        }
    }

    fn save(self, width: i32, height: i32, maximized: bool) {
        match self {
            Self::Main => config::save_window_state(width, height, maximized),
            Self::Compose => config::save_compose_window_state(width, height, maximized),
        }
    }
}

/// Saves the main window's size and maximized state.
pub(super) fn save_window_geometry(w: &adw::ApplicationWindow) {
    save_geometry(w.upcast_ref(), Geometry::Main);
}

/// Saves a window's size and maximized state. Only the geometry: on
/// Wayland the compositor owns placement and the monitor. A maximized
/// window keeps the size saved before it was maximized, and a fullscreen
/// one leaves the saved state alone: its size is the monitor's.
fn save_geometry(w: &gtk::Window, which: Geometry) {
    if w.is_fullscreen() {
        return;
    }
    let maximized = w.is_maximized();
    let (width, height) = if maximized {
        let (sw, sh, _) = which.load();
        (sw, sh)
    } else if w.width() > 0 {
        (w.width(), w.height())
    } else {
        // Unmapped, it has no size of its own, but its default size
        // follows every resize.
        w.default_size()
    };
    if width > 0 && height > 0 {
        which.save(width, height, maximized);
    }
}

/// Save the geometry a second after it changes, not only on close (#642):
/// a logout or a restart ends Hylki without a close, and with Run in
/// Background the window was closed long before, at another size. A
/// window hidden before that second is up saves at once, as it goes: a
/// compose window resized and then sent at once still counts.
pub(super) fn save_geometry_on_change(window: &impl IsA<gtk::Window>, which: Geometry) {
    let window: &gtk::Window = window.upcast_ref();
    let due = std::rc::Rc::new(std::cell::Cell::new(false));
    let pending = due.clone();
    let changed = move |w: &gtk::Window| {
        if due.replace(true) {
            return;
        }
        let (w, due) = (w.downgrade(), due.clone());
        gtk::glib::timeout_add_seconds_local_once(1, move || {
            // A hidden window's size is not one the user chose, and one
            // hidden since was saved as it went.
            if due.replace(false) {
                if let Some(w) = w.upgrade().filter(|w| w.is_visible()) {
                    save_geometry(&w, which);
                }
            }
        });
    };
    for property in ["default-width", "default-height", "maximized"] {
        let changed = changed.clone();
        window.connect_notify_local(Some(property), move |w, _| changed(w));
    }
    window.connect_unmap(move |w| {
        if pending.replace(false) {
            save_geometry(w, which);
        }
    });
}

/// Exits the process the moment state is saved. Letting GTK, WebKit and
/// the per-account worker threads tear down the normal way can abort — a
/// Rust panic fired from a GObject dispose callback becomes SIGABRT, which
/// the Flatpak surfaces as a crash notification. Nothing else needs
/// persisting on quit: accounts and settings are written as they change,
/// held sends are parked, the keyring's share once its thread is done.
pub(super) fn exit_now(
    outgoing: &super::outgoing::OutgoingList,
    merges: &super::merge_send::MergeRuns,
) -> ! {
    super::outgoing::park_held(outgoing);
    super::merge_send::park_waiting(merges);
    finish_keyring_writes();
    crate::mail::stop_agents();
    // No assistant can reach an app that has gone.
    crate::mcp::remove_socket();
    std::process::exit(0)
}

const MIN_HEIGHT: i32 = 360;

/// The least the panes beside the docked sidebar take: the page on show's
/// floor, or the mail's where that is wider (see `follow_content_floor`).
pub(super) fn panes_floor(stack: &gtk::Stack) -> i32 {
    let panes = stack.measure(gtk::Orientation::Horizontal, -1).0;
    let mail = stack
        .child_by_name("mail")
        .map_or(0, |m| m.measure(gtk::Orientation::Horizontal, -1).0);
    panes.max(mail)
}

/// Keep the phone layout's breakpoint at what is on show (#624, #728): the
/// sidebar rail beside the panes at their floors. Narrower than that, the
/// phone layout takes over, so the window itself goes down to a phone's
/// width. The panes' needs change as the toolbar folds, Focus Mode hides
/// parts of a header or the gallery opens, and each of those draws a
/// frame, so the floor is checked after every one: an unchanged measure
/// comes from GTK's cache. In the phone layout the panes measure as they
/// are laid out there, so the breakpoint stays where it was last seen.
///
/// The day panel is not part of the floor: where it does not fit beside
/// the panes at theirs, it floats over them. Neither the room beside the
/// sidebar nor the panes' floor depends on where the panel is, and the
/// panel is measured as it is on screen, so the choice cannot go back and
/// forth.
fn follow_content_floor(
    root: &adw::ApplicationWindow,
    widgets: &AppModelWidgets,
    phone: std::rc::Rc<std::cell::Cell<bool>>,
    laid_out: std::rc::Rc<std::cell::Cell<bool>>,
    breakpoint: adw::Breakpoint,
    rail_breakpoint: adw::Breakpoint,
    sender: &ComponentSender<AppModel>,
) {
    use super::phone::{narrower_than, PHONE_HEIGHT, PHONE_WIDTH};
    let stack = widgets.content_stack.downgrade();
    let split = widgets.day_split.downgrade();
    let peek = widgets.peek_split.downgrade();
    let floor = std::rc::Rc::new(std::cell::Cell::new(0));
    let rail_floor = std::rc::Rc::new(std::cell::Cell::new(0));
    let float = std::rc::Rc::new(std::cell::Cell::new(false));
    let shown_panel = std::rc::Rc::new(std::cell::Cell::new(0));
    let sender = sender.input_sender().clone();
    let fit = move |win: &adw::ApplicationWindow| {
        let (Some(stack), Some(split), Some(peek)) = (stack.upgrade(), split.upgrade(), peek.upgrade())
        else {
            return;
        };
        // Every page has a phone layout that fits PHONE_WIDTH (#728); one
        // that comes out wider still holds the window to its own floor
        // rather than be cut off at the edge.
        let mut width = PHONE_WIDTH;
        // The breakpoint lets go a frame before the model lays the panes
        // out for the desktop: measured then, the phone's one pane set both
        // floors low, and the full sidebar docked for a frame.
        let height = if phone.get() || laid_out.get() {
            if stack.visible_child_name().as_deref() != Some("mail") {
                width = width.max(stack.measure(gtk::Orientation::Horizontal, -1).0);
            }
            PHONE_HEIGHT
        } else {
            let panes = stack.measure(gtk::Orientation::Horizontal, -1).0;
            let wide = super::sidebar_peek::SIDEBAR_RAIL_WIDTH as i32 + panes;
            if floor.replace(wide) != wide {
                breakpoint.set_condition(Some(&narrower_than(wide)));
            }
            // The sidebar keeps one width (the floating one's, which is the
            // docked one's outside the phone layout, #769), so without room
            // for it beside the panes' floor it goes to its rail rather
            // than squeeze them. The mail's floor counts whatever page is
            // up: Calendar's and Contacts' are far narrower, and following
            // them alone docked the full sidebar in a half-screen window the
            // moment one opened, where the mail and the gallery keep the
            // rail and float the sidebar over the page.
            let expanded = peek.max_sidebar_width().ceil() as i32 + panes_floor(&stack);
            if rail_floor.replace(expanded) != expanded {
                rail_breakpoint.set_condition(Some(&narrower_than(expanded)));
            }
            // Not laid out yet: nothing to go by.
            if split.width() > 0 {
                let measured = split
                    .sidebar()
                    .map_or(0, |p| p.measure(gtk::Orientation::Horizontal, -1).0);
                // On screen, the panel carries the window's controls; put
                // away, it gives them back and measures narrower, which
                // would dock it again at once. It is measured as it shows.
                let panel = if split.shows_sidebar() || shown_panel.get() == 0 {
                    if split.shows_sidebar() {
                        shown_panel.set(measured);
                    }
                    measured
                } else {
                    shown_panel.get()
                };
                let no_room = crate::ui::side_panel::room_right_of(&split, win) < panes + panel;
                if float.replace(no_room) != no_room {
                    // At once as well as in the model: the frame drawn
                    // meanwhile would have the panel cut off at the edge.
                    split.set_collapsed(no_room);
                    let _ = sender.send(AppMsg::SidePanelFloat(no_room));
                }
            }
            MIN_HEIGHT
        };
        if win.width_request() != width || win.height_request() != height {
            win.set_size_request(width, height);
        }
    };
    // Before the first frame too: the window opens at the floor.
    root.connect_realize(move |win| {
        fit(win);
        let Some(clock) = win.frame_clock() else {
            return;
        };
        let (win, fit) = (win.downgrade(), fit.clone());
        clock.connect_after_paint(move |_| {
            if let Some(win) = win.upgrade() {
                fit(&win);
            }
        });
    });
}

impl AppModel {
    /// Hand the reader the window's trips into the background (#727), where
    /// it ends its web process. Whatever hides the window counts: the close
    /// button with Run in Background on, or the tray.
    pub(super) fn release_reader_when_hidden(&self, root: &adw::ApplicationWindow) {
        let reader = self.message_view.sender().clone();
        root.connect_visible_notify(move |w| {
            if !w.is_visible() {
                reader.emit(crate::ui::message_view::MessageViewInput::Backgrounded);
            }
        });
    }

    /// Restore the last window size + maximized state (Wayland can't restore
    /// position/monitor).
    pub(super) fn init_window_size(
        &self,
        root: &adw::ApplicationWindow,
        widgets: &AppModelWidgets,
        sender: &ComponentSender<Self>,
    ) {
        let (win_w, win_h, win_max) = Geometry::Main.load();
        root.set_default_size(win_w, win_h);
        if win_max {
            root.maximize();
        }
        if self.start_fullscreen {
            root.fullscreen();
        }
        save_geometry_on_change(root, Geometry::Main);
        // Below this width the sidebar drops to its icon rail automatically,
        // which leaves the list and the reader their room when the window is
        // tiled to half of a 1920px screen. The width is a start: once laid
        // out, it is the sidebar's beside the panes' floor (see
        // follow_content_floor). With a breakpoint present the window
        // no longer derives its minimum size from its content, so it is given
        // one (see follow_content_floor).
        let narrow = adw::Breakpoint::new(adw::BreakpointCondition::new_length(
            adw::BreakpointConditionLengthType::MaxWidth,
            1094.0,
            adw::LengthUnit::Px,
        ));
        // Narrower still, the phone layout (#728). Added last, it is the
        // one that applies where both match, so either one passing says
        // only that the window changed shape: which applies is asked then.
        let phone = self.phone.breakpoint.clone();
        for bp in [&narrow, &phone] {
            let s = sender.clone();
            bp.connect_apply(move |_| s.input(AppMsg::WindowShape));
            let s = sender.clone();
            bp.connect_unapply(move |_| s.input(AppMsg::WindowShape));
        }
        let applied = self.phone.applied.clone();
        phone.connect_apply(move |_| applied.set(true));
        let applied = self.phone.applied.clone();
        phone.connect_unapply(move |_| applied.set(false));
        root.add_breakpoint(narrow.clone());
        root.add_breakpoint(phone.clone());
        let _ = self.phone.rail_breakpoint.set(narrow.clone());
        follow_content_floor(
            root,
            widgets,
            self.phone.applied.clone(),
            self.phone.laid_out.clone(),
            phone,
            narrow,
            sender,
        );
        {
            let s = sender.clone();
            let guard = self.peek_transition.clone();
            widgets
                .peek_split
                .connect_show_sidebar_notify(move |split| {
                    tracing::info!(
                        "peek: show-sidebar notify shown={} guarded={}",
                        split.shows_sidebar(),
                        guard.get()
                    );
                    // Only a *user* dismissal (scrim click / swipe) counts — our
                    // own open/close transitions notify too.
                    if !guard.get() && !split.shows_sidebar() {
                        s.input(AppMsg::SidebarPeekDismissed);
                    }
                });
        }
    }

    /// GNOME's Background Apps menu quits an app by activating its `quit`
    /// action over D-Bus, falling back to `flatpak kill` if nothing answers
    /// within five seconds. Without this the ✕ there would be a hard kill.
    pub(super) fn install_app_actions(
        &self,
        root: &adw::ApplicationWindow,
        sender: &ComponentSender<Self>,
    ) {
        let app = relm4::main_application();
        app.add_action(&self.show_accounts_action);
        app.add_action(&self.compose_button_action);
        app.add_action(&self.account_rail_action);
        app.add_action(&self.focus_action);
        app.add_action(&self.reading_pane_action);
        let window = root.clone();
        let outgoing = self.outgoing.clone();
        let merges = self.merges.clone();
        let quit = gtk::gio::SimpleAction::new("quit", None);
        quit.connect_activate(move |_, _| {
            if crate::ui::passphrase::holds_a_message() {
                return;
            }
            // Same teardown as closing the last window: save the geometry,
            // then exit rather than unwinding through GTK and WebKit.
            save_window_geometry(&window);
            crate::desktop::background::set_status("");
            exit_now(&outgoing, &merges)
        });
        app.add_action(&quit);
        gtk::prelude::GtkApplicationExt::set_accels_for_action(&app, "app.quit", &["<Ctrl>q"]);
        // Ctrl+Shift+A shows or hides the sidebar's account sections,
        // Ctrl+Shift+B its New Message button (#750) and Ctrl+Shift+C opens
        // the console, but in a composer they are Thunderbird's Attach, Bcc
        // and Cc (#490, #491). An application key
        // reaches the main window before the composer in it, so the two
        // belong to actions of their own that ask where the focus is
        // (AppMsg::ComposerKey). The menus keep the real actions, with
        // the keys shown beside them, so a click there never reaches a
        // composer that had the focus before.
        for (name, keyval, accel) in [
            ("accounts-key", gtk::gdk::Key::a, "<Ctrl><Shift>a"),
            ("compose-button-key", gtk::gdk::Key::b, "<Ctrl><Shift>b"),
            ("console-key", gtk::gdk::Key::c, "<Ctrl><Shift>c"),
        ] {
            let action = gtk::gio::SimpleAction::new(name, None);
            let s = sender.clone();
            action.connect_activate(move |_, _| s.input(AppMsg::ComposerKey(keyval)));
            app.add_action(&action);
            gtk::prelude::GtkApplicationExt::set_accels_for_action(
                &app,
                &format!("app.{name}"),
                &[accel],
            );
        }
        // Ctrl+Alt+1, 2 and 3: the reader right of the list, below it, or
        // off (#475). The menu shows them beside its radio items.
        for (pane, accel) in [
            (config::ReadingPane::Right, "<Ctrl><Alt>1"),
            (config::ReadingPane::Below, "<Ctrl><Alt>2"),
            (config::ReadingPane::Off, "<Ctrl><Alt>3"),
        ] {
            gtk::prelude::GtkApplicationExt::set_accels_for_action(
                &app,
                &format!("app.reading-pane::{}", pane.key()),
                &[accel],
            );
        }
        // Ctrl+Shift+D shows or hides the calendar's day panel (#715).
        let day_panel = gtk::gio::SimpleAction::new("day-panel", None);
        let s = sender.clone();
        day_panel.connect_activate(move |_, _| s.input(AppMsg::ToggleDayPanel));
        app.add_action(&day_panel);
        gtk::prelude::GtkApplicationExt::set_accels_for_action(
            &app,
            "app.day-panel",
            &["<Ctrl><Shift>d"],
        );
        // Ctrl+Shift+O the task panel, in the same place (#783): O for
        // to-do, the letters of "task" being taken.
        let task_panel = gtk::gio::SimpleAction::new("task-panel", None);
        let s = sender.clone();
        task_panel.connect_activate(move |_, _| s.input(AppMsg::ToggleTaskPanel));
        app.add_action(&task_panel);
        gtk::prelude::GtkApplicationExt::set_accels_for_action(
            &app,
            "app.task-panel",
            &["<Ctrl><Shift>o"],
        );
        // F9 folds or opens the sidebar, as the sidebar button does: GNOME's
        // key for a sidebar (Files, Text Editor, Builder).
        let toggle_sidebar = gtk::gio::SimpleAction::new("toggle-sidebar", None);
        let s = sender.clone();
        toggle_sidebar.connect_activate(move |_, _| s.input(AppMsg::ToggleSidebar));
        app.add_action(&toggle_sidebar);
        gtk::prelude::GtkApplicationExt::set_accels_for_action(
            &app,
            "app.toggle-sidebar",
            &["F9"],
        );
        // Ctrl+Shift+L switches the classic layout on and off (L for
        // Layout, the menu it is in).
        gtk::prelude::GtkApplicationExt::set_accels_for_action(
            &app,
            "app.classic-layout",
            &["<Ctrl><Shift>l"],
        );
        // Ctrl+Shift+F switches Focus Mode on and off.
        gtk::prelude::GtkApplicationExt::set_accels_for_action(
            &app,
            "app.focus-mode",
            &["<Ctrl><Shift>f"],
        );
        // F5 checks for new mail, as Refresh does, whichever key map is
        // on (#678).
        let refresh = gtk::gio::SimpleAction::new("refresh", None);
        let s = sender.clone();
        refresh.connect_activate(move |_, _| s.input(AppMsg::Refresh));
        app.add_action(&refresh);
        gtk::prelude::GtkApplicationExt::set_accels_for_action(&app, "app.refresh", &["F5"]);
        // Ctrl+ / Ctrl- / Ctrl+0: message zoom, the bodies alone. The
        // = key stands in for + on layouts where + needs Shift, and the
        // keypad's keys count too, as in every browser.
        for (name, step, keys) in [
            (
                "zoom-in",
                1i8,
                &["<Ctrl>plus", "<Ctrl>equal", "<Ctrl>KP_Add"][..],
            ),
            ("zoom-out", -1, &["<Ctrl>minus", "<Ctrl>KP_Subtract"][..]),
            ("zoom-reset", 0, &["<Ctrl>0", "<Ctrl>KP_0"][..]),
        ] {
            let action = gtk::gio::SimpleAction::new(name, None);
            let s = sender.clone();
            action.connect_activate(move |_, _| s.input(AppMsg::ZoomKey(step)));
            app.add_action(&action);
            gtk::prelude::GtkApplicationExt::set_accels_for_action(
                &app,
                &format!("app.{name}"),
                keys,
            );
        }
        // Ctrl+W closes the window only (issue #64): with "run in the
        // background" on, mail keeps arriving — unlike Ctrl+Q, which
        // quits outright. GTK's built-in window.close action does
        // exactly the same as the titlebar's close button.
        gtk::prelude::GtkApplicationExt::set_accels_for_action(&app, "window.close", &["<Ctrl>w"]);

        // Activating the app again — its icon, a notification, or the
        // autostart entry — brings the hidden window back rather than doing
        // nothing.
        let window = root.clone();
        // Started hidden? Then the first activation is this very launch, and
        // presenting here would undo it. Every activation after that is a
        // person asking for the window.
        let pending_hidden_start =
            std::cell::Cell::new(crate::HIDDEN_START.load(std::sync::atomic::Ordering::Relaxed));
        app.connect_activate(move |_| {
            if pending_hidden_start.replace(false) {
                return;
            }
            crate::desktop::session::present_window(&window);
        });
    }
}

/// The window's action group (Settings, About, print, find, undo and redo
/// ...) and their accelerators. Undo and Redo are handed back for the model
/// to enable and disable.
pub(super) fn install_window_actions(
    root: &adw::ApplicationWindow,
    sender: &ComponentSender<AppModel>,
) -> (RelmAction<UndoAction>, RelmAction<RedoAction>) {
    let mut group = RelmActionGroup::<WindowActionGroup>::new();
    let accounts_sender = sender.clone();
    group.add_action(RelmAction::<AccountsAction>::new_stateless(move |_| {
        accounts_sender.input(AppMsg::OpenSettings);
    }));
    let updates_sender = sender.clone();
    group.add_action(RelmAction::<UpdatesAction>::new_stateless(move |_| {
        updates_sender.input(AppMsg::Updates(super::updates::UpdateMsg::ShowAlert));
    }));
    let prefs_sender = sender.clone();
    group.add_action(RelmAction::<PreferencesAction>::new_stateless(move |_| {
        prefs_sender.input(AppMsg::OpenPreferences);
    }));
    let about_sender = sender.clone();
    group.add_action(RelmAction::<AboutAction>::new_stateless(move |_| {
        about_sender.input(AppMsg::OpenAbout);
    }));
    let shortcuts_sender = sender.clone();
    group.add_action(RelmAction::<ShortcutsAction>::new_stateless(move |_| {
        shortcuts_sender.input(AppMsg::ShowShortcuts);
    }));
    let print_sender = sender.clone();
    group.add_action(RelmAction::<PrintAction>::new_stateless(move |_| {
        print_sender.input(AppMsg::PrintMessage);
    }));
    let preview_sender = sender.clone();
    group.add_action(RelmAction::<PrintPreviewAction>::new_stateless(move |_| {
        preview_sender.input(AppMsg::PrintPreview);
    }));
    let open_sender = sender.clone();
    group.add_action(RelmAction::<OpenFileAction>::new_stateless(move |_| {
        open_sender.input(AppMsg::PickMessageFile);
    }));
    let import_sender = sender.clone();
    group.add_action(RelmAction::<ImportMailAction>::new_stateless(move |_| {
        import_sender.input(AppMsg::ImportMail);
    }));
    // The status bar reveals itself for errors; this is the manual path
    // (the dedicated button is gone from the sidebar).
    let status_sender = sender.clone();
    {
        let s = sender.clone();
        group.add_action(RelmAction::<ConsoleAction>::new_stateless(move |_| {
            s.input(AppMsg::OpenConsole);
        }));
    }
    {
        let s = sender.clone();
        group.add_action(RelmAction::<FindAction>::new_stateless(move |_| {
            s.input(AppMsg::OpenListSearch);
        }));
    }
    let undo_action = {
        let s = sender.clone();
        RelmAction::<UndoAction>::new_stateless(move |_| s.input(AppMsg::Undo))
    };
    let redo_action = {
        let s = sender.clone();
        RelmAction::<RedoAction>::new_stateless(move |_| s.input(AppMsg::Redo))
    };
    group.add_action(undo_action.clone());
    group.add_action(redo_action.clone());
    group.add_action(RelmAction::<StatusBarAction>::new_stateless(move |_| {
        status_sender.input(AppMsg::ToggleNotifications);
    }));
    // A window action, so F11 in a message's own window leaves the main
    // window as it is. The state follows the window rather than the
    // other way round: the compositor can leave fullscreen on its own.
    let fullscreen = {
        let window = root.clone();
        RelmAction::<FullscreenAction>::new_stateful(&root.is_fullscreen(), move |_, on| {
            *on = !window.is_fullscreen();
            if *on {
                window.fullscreen();
            } else {
                window.unfullscreen();
            }
        })
    };
    {
        let action = fullscreen.gio_action().clone();
        root.connect_fullscreened_notify(move |w| {
            action.set_state(&w.is_fullscreen().to_variant());
        });
    }
    group.add_action(fullscreen);
    // Known to the menus a phone shows as sheets, for Undo's grey and the
    // Fullscreen tick.
    let group = group.into_action_group();
    root.insert_action_group(WindowActionGroup::NAME, Some(&group));
    crate::ui::context_menu::register_actions(WindowActionGroup::NAME, &group);

    // A real accelerator rather than a key handler: GTK matches these before
    // the keystroke reaches whatever has focus, so Ctrl+? works while reading
    // a message (the web view would otherwise swallow it). Both spellings are
    // bound because layouts disagree about whether Ctrl+Shift+/ arrives as
    // `question` or as `slash`, and F1 is the GNOME convention.
    relm4::main_application().set_accelerators_for_action::<PrintAction>(&["<Ctrl>p"]);
    relm4::main_application()
        .set_accelerators_for_action::<PrintPreviewAction>(&["<Ctrl><Shift>p"]);
    // A window action, so Ctrl+O opens a message file from the main window
    // and does nothing in a composer or message window (#398).
    relm4::main_application().set_accelerators_for_action::<OpenFileAction>(&["<Ctrl>o"]);
    relm4::main_application().set_accelerators_for_action::<StatusBarAction>(&["<Ctrl><Shift>s"]);
    relm4::main_application().set_accelerators_for_action::<FindAction>(&["<Ctrl>f"]);
    relm4::main_application().set_accelerators_for_action::<FullscreenAction>(&["F11"]);
    // On the menu's action, so the menu shows the keys beside Settings
    // (#513).
    relm4::main_application().set_accelerators_for_action::<AccountsAction>(&["<Ctrl>comma"]);
    relm4::main_application().set_accelerators_for_action::<ShortcutsAction>(&[
        "<Ctrl>question",
        "<Ctrl><Shift>question",
        "<Ctrl>slash",
        "<Ctrl><Shift>slash",
        "F1",
    ]);
    (undo_action, redo_action)
}
