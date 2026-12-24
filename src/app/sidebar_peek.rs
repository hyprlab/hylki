//! The sidebar's icon rail and the peek that slides the full sidebar over
//! the list.

use adw::prelude::*;
use relm4::prelude::*;

use crate::i18n::i18n;
use crate::ui::sidebar::SidebarInput;

use super::model::AppModel;
use super::msg::AppMsg;
use super::sidebar::set_sidebar_header_compact;
use super::AppModelWidgets;

/// The collapsed sidebar's width, the icon rail's and the account rail's
/// alike: the account rail's strip is exactly this wide.
pub(super) const SIDEBAR_RAIL_WIDTH: f64 = crate::ui::sidebar::ACCOUNT_RAIL_WIDTH as f64;

impl AppModel {
    /// Pin the floating hover-peek open as the normal side-by-side sidebar:
    /// the button on its edge, clicked at a width that can host the full
    /// sidebar, persists the expanded state: drop the panel, expand the
    /// docked sidebar's rows, and save.
    fn pin_sidebar_from_peek(&mut self) {
        tracing::info!("peek: pinned to side-by-side");
        // The list's own button takes over the spot.
        self.peek_button.set_visible(false);
        self.sidebar_peek = false;
        if !self.sidebar_layout_borrowed() {
            self.sidebar_collapsed = false;
        }
        self.rail_active = false;
        if let Some(peek) = self.peek_split.clone() {
            self.peek_transition.set(true);
            // At once, not slid away: the docked sidebar takes the panel's
            // place at the same width in the same frame, and the list's
            // button the floating one's spot, so nothing moves. libadwaita
            // animates the panel unless animations are off, so they are,
            // for this one change.
            let settings = gtk::Settings::default().filter(|s| s.is_gtk_enable_animations());
            if let Some(settings) = &settings {
                settings.set_gtk_enable_animations(false);
            }
            peek.set_show_sidebar(false);
            if let Some(settings) = &settings {
                settings.set_gtk_enable_animations(true);
            }
            self.peek_transition.set(false);
        }
        self.sync_module_holder();
        self.sidebar.emit(SidebarInput::SetCollapsed(false));
        // Side-by-side again, at the panel's width outright.
        if let Some(anim) = self.sidebar_anim.take() {
            anim.skip();
        }
        if let Some(split) = &self.sidebar_split {
            split.set_min_sidebar_width(self.sidebar_width());
            split.set_max_sidebar_width(self.sidebar_width());
        }
        self.compact_sidebar_header(false);
        if !self.sidebar_layout_borrowed() {
            self.save_sidebar_state();
        }
    }

    /// Close the floating sidebar overlay if it is open — navigation picked in
    /// it is done with it (mirrors how GNOME's own adaptive sidebars behave).
    pub(super) fn close_sidebar_peek(&mut self) {
        // The phone layout shows the list of what was picked.
        self.phone.reading = false;
        if self.sidebar_peek {
            self.rail_active = self.docked_rail();
            self.set_sidebar_peek(false, true);
        }
    }

    /// Hide or show the sidebar header's title and window controls (icon
    /// rail), and give the account rail its column in the header.
    pub(super) fn compact_sidebar_header(&self, compact: bool) {
        if let (Some(header), Some(menu)) = (self.sidebar_header.as_ref(), self.sidebar_menu.as_ref())
        {
            set_sidebar_header_compact(
                header,
                &self.sidebar_title,
                menu,
                &self.sidebar_refresh,
                &self.sidebar_rail_head,
                compact,
                self.rail_column(),
            );
        }
        self.arrange_peek_header();
    }

    /// The peek panel's header, which never folds to the rail: Refresh at
    /// the start, or with the account rail centred in a column over the
    /// strip whose line meets the strip's, as in the docked header. Left-hand
    /// window controls sit before the title, as there.
    pub(super) fn arrange_peek_header(&self) {
        let Some((header, refresh)) = self.peek_header.as_ref() else {
            return;
        };
        let head = &self.peek_rail_head;
        let Some(column) = head.first_child().and_downcast::<gtk::Box>() else {
            return;
        };
        let rail = self.rail_column();
        // The window's controls, when the desktop puts them on the left:
        // with the rail they are `head`'s, after its column, as in the
        // docked header. Narrow, where the docked sidebar is the bare rail,
        // this panel is the only place they show.
        header.set_show_start_title_buttons(!rail);
        if refresh.parent().as_ref() == Some(column.upcast_ref()) {
            if rail {
                return;
            }
            column.remove(refresh);
            header.remove(head);
        } else if !rail {
            return;
        } else {
            header.remove(refresh);
        }
        if rail {
            refresh.set_hexpand(true);
            refresh.set_halign(gtk::Align::Center);
            column.append(refresh);
            header.add_css_class("account-rail-header");
            header.pack_start(head);
        } else {
            refresh.set_hexpand(false);
            refresh.set_halign(gtk::Align::Fill);
            header.remove_css_class("account-rail-header");
            header.pack_start(refresh);
        }
    }

    /// Open or close the narrow-window sidebar *peek*: the expanded panel
    /// (the second sidebar instance, with its own header) sliding out over
    /// the panes from the rail's right edge, through the nested split view's
    /// overlay mode. The docked rail is not involved: it keeps its rows,
    /// header and width throughout and stays clickable beside the panel.
    /// `animate` is advisory — libadwaita animates the overlay itself.
    pub(super) fn set_sidebar_peek(&mut self, open: bool, animate: bool) {
        let Some(peek) = self.peek_split.clone() else {
            return;
        };
        tracing::info!(
            "peek: set open={open} animate={animate} (was peek={}, shown={})",
            self.sidebar_peek,
            peek.shows_sidebar()
        );
        self.sidebar_peek = open;
        self.peek_by_hover = false;
        // The notify our own transition emits must not read as a dismissal.
        self.peek_transition.set(true);
        peek.set_show_sidebar(open);
        self.peek_transition.set(false);
        self.sync_module_holder();
    }

    /// Tell the two sidebar instances which one is on screen, so the
    /// gallery's controls and the modules' searches, lent to both, sit in
    /// that one: the peek panel while it is open, else the docked sidebar.
    /// A phone's drawer is the peek too, but there the modules keep their
    /// controls in their own pages.
    pub(super) fn sync_module_holder(&self) {
        let peek = self.sidebar_peek && !self.phone.on;
        // The one giving them up first, so the other takes them last.
        if peek {
            self.sidebar.emit(SidebarInput::HoldModules(false));
            self.peek_sidebar.emit(SidebarInput::HoldModules(true));
        } else {
            self.peek_sidebar.emit(SidebarInput::HoldModules(false));
            self.sidebar.emit(SidebarInput::HoldModules(true));
        }
    }

    /// Send a state update to both sidebar instances — the docked rail and
    /// the peek panel show the same accounts, counts and rows.
    pub(super) fn sidebars_emit(&self, msg: SidebarInput) {
        self.peek_sidebar.emit(msg.clone());
        self.sidebar.emit(msg);
    }

    /// Highlight what the app now shows in both sidebar instances. The one
    /// the user clicked already has it (its guard makes this a no-op), the
    /// other follows; neither reports back.
    pub(super) fn mirror_selection(&self, sel: crate::ui::sidebar::Sel) {
        self.sidebars_emit(SidebarInput::MirrorSelection(sel));
    }

    /// Smoothly animate the sidebar rail between its expanded width and the
    /// narrow icon-only width by interpolating the split view's pinned width.
    fn animate_sidebar(&mut self, collapsing: bool) {
        let Some(split) = self.sidebar_split.clone() else {
            return;
        };
        // Start from the current on-screen width; fall back to sensible defaults.
        let from = split
            .sidebar()
            .map(|w| w.width() as f64)
            .filter(|w| *w > 1.0)
            .unwrap_or(if collapsing {
                256.0
            } else {
                SIDEBAR_RAIL_WIDTH
            });
        let to = if collapsing {
            SIDEBAR_RAIL_WIDTH
        } else {
            self.sidebar_width()
        };

        let s = split.clone();
        let target = adw::CallbackAnimationTarget::new(move |v| {
            s.set_min_sidebar_width(v);
            s.set_max_sidebar_width(v);
        });
        let anim = adw::TimedAnimation::new(&split, from, to, 200, target);
        anim.set_easing(adw::Easing::EaseOutCubic);
        anim.play();
        self.sidebar_anim = Some(anim);
    }

    /// Whether the icon rail marks unread folders with a dot instead of a
    /// count: the setting, in and out of Focus Mode.
    pub(super) fn rail_dots_now(&self) -> bool {
        self.rail_dots
    }

    /// Whether the docked sidebar is folded to its rail. `rail_active` says
    /// no while the floating peek is out, since the expanded sidebar is then
    /// on screen, but the docked one under the panel is still the rail, and
    /// what sizes or lays out the docked one must not open it. In Magic
    /// Focus Mode the panel can be out with the docked sidebar open too.
    pub(super) fn docked_rail(&self) -> bool {
        self.rail_active || (self.sidebar_peek && !self.phone.on && self.rail_wanted())
    }

    /// Whether the sidebar is folded on screen, to the account rail's strip
    /// or the icon rail: the window is too narrow for the full sidebar, or
    /// Focus Mode folds it while it is on, or else the user folded it
    /// themselves. Only the last of those is ever saved.
    pub(super) fn rail_wanted(&self) -> bool {
        self.auto_rail || self.sidebar_layout_borrowed() || self.sidebar_collapsed
    }

    /// Whether the sidebar's fold is Focus Mode's for the while: folding or
    /// opening it is a look for as long as the mode lasts and never the
    /// layout the user keeps. Nothing is saved while this holds, and ending
    /// the mode gives back exactly the sidebar it took over, whatever was
    /// done to it meanwhile.
    fn sidebar_layout_borrowed(&self) -> bool {
        self.focus.active(crate::config::FocusPart::RailSidebar)
    }

    /// Put the rail up or take it down to match [`Self::rail_wanted`],
    /// animating the split the way the toggle does. Persists nothing.
    pub(super) fn sync_rail(&mut self) {
        let want = self.rail_wanted();
        // A floating peek is the expanded sidebar by another name, over the
        // rail. With the rail still wanted it folds away; with the sidebar
        // to open (Focus Mode ending) the docked one takes its place at
        // once, as a pin does, rather than open under it.
        if self.sidebar_peek {
            if !want {
                self.pin_sidebar_from_peek();
                return;
            }
            self.rail_active = true;
            self.set_sidebar_peek(false, true);
        }
        if want != self.rail_active {
            self.rail_active = want;
            self.sidebar.emit(SidebarInput::SetCollapsed(want));
            self.animate_sidebar(want);
            self.compact_sidebar_header(want);
        }
    }

    /// The messages the router sends here (see `AppModel::route`).
    pub(super) fn on_sidebar_peek(&mut self, msg: AppMsg) {
        match msg {
            AppMsg::SidebarCollapsed(collapsed) => {
                tracing::info!(
                    "peek: sidebar reports collapsed={collapsed} (peek={} auto_rail={} rail_active={})",
                    self.sidebar_peek, self.auto_rail, self.rail_active
                );
                // The sidebar component has already switched its own rows; this
                // is the app-side reaction (split widths, header, persistence).
                // At a width that can host the full sidebar, the arrow inside a
                // floating peek PINS it: the sidebar becomes the normal
                // side-by-side pane (persisted) and hover-expand goes dormant
                // until it is collapsed again. In the narrow window the toggle
                // only opens/closes the overlay — there is no room to pin.
                if self.sidebar_peek && !self.auto_rail && collapsed {
                    self.pin_sidebar_from_peek();
                } else if self.auto_rail {
                    // Narrow window: the rail never expands in place — put
                    // its rows straight back and float the peek panel out
                    // (or fold it) instead. Only a showcase toggle gets here;
                    // the header button goes through AppMsg::ToggleSidebar.
                    self.sidebar.emit(SidebarInput::SetCollapsed(true));
                    self.rail_active = true;
                    self.set_sidebar_peek(!collapsed, true);
                } else {
                    // Focus Mode holding the rail borrows the sidebar's
                    // layout: expanding it for a moment is a look, not a
                    // choice, so only what is on screen moves.
                    if !self.sidebar_layout_borrowed() {
                        self.sidebar_collapsed = collapsed;
                    }
                    self.rail_active = collapsed;
                    self.animate_sidebar(collapsed);
                    self.compact_sidebar_header(collapsed);
                    if !self.sidebar_layout_borrowed() {
                        self.save_sidebar_state();
                    }
                }
            }

            AppMsg::AutoRail(on) => {
                tracing::info!("peek: auto-rail {on} (peek={})", self.sidebar_peek);
                self.auto_rail = on;
                if !on && self.sidebar_peek {
                    // Widened with the panel open: fold it back before the
                    // split view returns to side-by-side.
                    self.set_sidebar_peek(false, false);
                    self.rail_active = true;
                }
                // The rail wins while the window is narrow; the user's own
                // choice comes back the moment there is room again. Nothing is
                // persisted here — this is the window's shape, not a preference.
                let want = self.rail_wanted();
                if want != self.rail_active {
                    self.rail_active = want;
                    self.sidebar.emit(SidebarInput::SetCollapsed(want));
                    self.animate_sidebar(want);
                    self.compact_sidebar_header(want);
                }
            }

            AppMsg::ToggleSidebar => self.toggle_sidebar(),

            // The expanded widths follow the text; the rail's does not.
            AppMsg::TextScaleChanged => self.apply_sidebar_widths(),

            AppMsg::SidebarPeekDismissed => {
                tracing::info!("peek: dismissed (peek={})", self.sidebar_peek);
                if self.sidebar_peek {
                    self.rail_active = self.docked_rail();
                    self.set_sidebar_peek(false, true);
                }
            }

            AppMsg::SidebarButtonRest(bounds) => {
                // The setting: resting on the sidebar button floats the full
                // sidebar out without a click, whether the rail comes from
                // the narrow-window breakpoint or the user's own collapse.
                // The same peek the button opens in a narrow window,
                // dismissed the same ways (navigation, or a click outside
                // the panel); the button on its edge pins it.
                if self.sidebar_hover_expand && self.rail_wanted() && !self.sidebar_peek && !self.phone.on {
                    self.rail_active = false;
                    self.set_sidebar_peek(true, true);
                    self.peek_by_hover = true;
                    self.peek_hover_at.set(Some(std::time::Instant::now()));
                    // Where there is room to pin it, a button rides out on
                    // the panel's edge; in a narrow window the panel is all
                    // the sidebar there is, and Focus Mode never pins it.
                    if !self.auto_rail && !self.focus.enabled {
                        self.show_peek_button(bounds);
                    }
                }
            }
            AppMsg::SidebarPeekLeft => {
                // Only a peek the hover opened folds away by itself; one
                // opened with a click waits for a click outside it.
                if self.sidebar_peek && self.peek_by_hover {
                    tracing::info!("peek: pointer left");
                    self.rail_active = self.docked_rail();
                    self.set_sidebar_peek(false, true);
                }
            }
            _ => unreachable!("not routed to on_sidebar_peek"),
        }
    }

    /// The message-pane header's sidebar button: flip the sidebar between the
    /// expanded pane and the icon rail. Routed through the sidebar component so
    /// its CollapsedChanged output drives the same peek/pin/persist logic as
    /// ever (see `SidebarCollapsed`).
    fn toggle_sidebar(&mut self) {
        tracing::info!(
            "peek: toggle button (peek={} auto_rail={} rail_active={})",
            self.sidebar_peek,
            self.auto_rail,
            self.rail_active
        );
        if self.toggle_magic_sidebar() {
            return;
        }
        // The phone layout has no docked sidebar: the button opens and
        // closes the drawer.
        if self.phone.on {
            let open = !self.sidebar_peek;
            self.rail_active = !open;
            self.set_sidebar_peek(open, true);
            return;
        }
        // Focus Mode never docks the sidebar beside the panes, which would
        // undo the mode: the button floats it out over them, as resting on
        // the button does, and folds it away again. Once the mode ends the
        // button docks it as ever. A sidebar the mode left docked (its fold
        // switch off) still folds with a click.
        if self.focus.enabled && (self.sidebar_peek || self.rail_active) {
            if self.sidebar_peek && just_hovered(&self.peek_hover_at) {
                // The click reached the button while the panel the hover
                // opened was still sliding over it.
                return;
            }
            if self.sidebar_peek {
                self.rail_active = true;
                self.set_sidebar_peek(false, true);
            } else {
                self.rail_active = false;
                self.set_sidebar_peek(true, true);
                self.peek_by_hover = true;
            }
            return;
        }
        // Self-healing: with no peek open, the split should always be
        // un-collapsed and showing (rail or side-by-side). If it ended
        // hidden — a lost race in the peek machinery left users with no
        // sidebar and a dead button until relaunch (seen on 1.17.1) —
        // the button's job is to bring the sidebar back, not to feed
        // a toggle into state that already lost the plot: repair to
        // the rail first, then toggle normally from there.
        if self.sidebar_peek {
            if self.auto_rail {
                // Narrow window: the button folds the floating peek
                // back to the rail.
                self.rail_active = true;
                self.set_sidebar_peek(false, true);
            } else {
                // A hover peek at a width with room for the full
                // sidebar: the button pins it side by side.
                self.pin_sidebar_from_peek();
            }
        } else {
            if let Some(split) = self.sidebar_split.clone() {
                if split.is_collapsed() || !split.shows_sidebar() {
                    tracing::info!(
                        "peek: toggle found split hidden (collapsed={} shown={}) — repairing",
                        split.is_collapsed(),
                        split.shows_sidebar()
                    );
                    self.rail_active = true;
                    self.sidebar.emit(SidebarInput::SetCollapsed(true));
                    self.compact_sidebar_header(true);
                    self.peek_transition.set(true);
                    split.set_min_sidebar_width(SIDEBAR_RAIL_WIDTH);
                    split.set_max_sidebar_width(SIDEBAR_RAIL_WIDTH);
                    split.set_collapsed(false);
                    split.set_show_sidebar(true);
                    self.peek_transition.set(false);
                }
            }
            if self.auto_rail {
                // Narrow window: the toggle floats the peek panel
                // out beside the rail; the rail itself never expands.
                self.rail_active = false;
                self.set_sidebar_peek(true, true);
            } else {
                self.sidebar.emit(SidebarInput::ToggleCollapsed);
            }
        }
    }

    /// Head Main Menu → Layout's sidebar group with what F9 and the sidebar
    /// button would do now: Expand Sidebar while it is folded, else
    /// Collapse Sidebar (a floating one included, which they fold away).
    /// A menu item's label is fixed, so the item is replaced when that
    /// changes.
    pub(super) fn sync_sidebar_menu_item(&mut self) {
        let folded = self.rail_active;
        if self.sidebar_menu_folded == Some(folded) {
            return;
        }
        if self.sidebar_menu_folded.is_some() {
            self.sidebar_section.remove(0);
        }
        self.sidebar_menu_folded = Some(folded);
        let label = if folded {
            i18n("Expand Sidebar")
        } else {
            i18n("Collapse Sidebar")
        };
        let item = super::palette::keyed_item(&label, "app.toggle-sidebar");
        self.sidebar_section.insert_item(0, &item);
    }

    /// The button on the edge of a peek opened by hovering: as far right
    /// of the panel's edge, and as far down, as the rested-on button
    /// (`bounds`, across the window) is from the folded sidebar's edge,
    /// which is where the list's button lands once the sidebar is pinned.
    fn show_peek_button(&self, bounds: [f32; 4]) {
        let (Some(split), Some(overlay)) = (self.sidebar_split.as_ref(), self.peek_button.parent())
        else {
            return;
        };
        let (Some(root), Some(docked)) = (overlay.root(), split.sidebar()) else {
            return;
        };
        let (Some(edge), Some(origin)) = (
            docked.compute_bounds(&root),
            overlay.compute_point(&root, &gtk::graphene::Point::zero()),
        ) else {
            return;
        };
        self.peek_button_at
            .set([bounds[0] - (edge.x() + edge.width()), bounds[1] - origin.y()]);
        self.peek_button.set_visible(true);
    }

    /// The sidebar buttons' hover: with the setting on, resting on the
    /// message list's sidebar button floats the peek panel out (the other
    /// pages wire their buttons themselves), and a button on the panel's
    /// edge, following it in and out, pins it.
    pub(super) fn init_hover_peek(
        &self,
        widgets: &AppModelWidgets,
        sender: &ComponentSender<Self>,
    ) {
        let s = sender.input_sender().clone();
        crate::ui::sidebar::on_sidebar_button_rest(&widgets.list_sidebar_btn, move |b| {
            let _ = s.send(AppMsg::SidebarButtonRest(b));
        });
        let button = &self.peek_button;
        button.set_tooltip_text(Some(&i18n("Expand sidebar")));
        button.add_css_class("flat");
        button.add_css_class("peek-sidebar-button");
        button.set_halign(gtk::Align::Start);
        button.set_valign(gtk::Align::Start);
        button.set_visible(false);
        let s = sender.input_sender().clone();
        button.connect_clicked(move |_| {
            let _ = s.send(AppMsg::ToggleSidebar);
        });
        widgets.window_overlay.add_overlay(button);
        watch_peek_leave(widgets, button, sender);
        // The hover floats the panel out under the pointer, its header over
        // the list's: a click meant for the list's sidebar button landed on
        // the window's close button there and quit (#770).
        let hovered = self.peek_hover_at.clone();
        let guard = gtk::GestureClick::new();
        guard.set_propagation_phase(gtk::PropagationPhase::Capture);
        guard.connect_pressed(move |gesture, _, _, _| {
            if just_hovered(&hovered) {
                gesture.set_state(gtk::EventSequenceState::Claimed);
            }
        });
        widgets.peek_header.add_controller(guard);
        // Each frame it is shown, the button keeps to the panel's edge as
        // the panel slides, and goes once a closing panel is out of sight.
        let peek = widgets.peek_split.clone();
        let overlay = widgets.window_overlay.clone();
        let at = self.peek_button_at.clone();
        button.add_tick_callback(move |button, _| {
            let edge = peek
                .sidebar()
                .filter(|panel| panel.is_child_visible())
                .and_then(|panel| panel.compute_bounds(&overlay))
                .map(|b| b.x() + b.width());
            match edge {
                Some(edge) if peek.shows_sidebar() || edge > 0.5 => {
                    let [dx, dy] = at.get();
                    button.set_margin_start((edge + dx).round().max(0.0) as i32);
                    button.set_margin_top(dy.round().max(0.0) as i32);
                }
                _ => button.set_visible(false),
            }
            gtk::glib::ControlFlow::Continue
        });
        if let Some(settings) = gtk::Settings::default() {
            let s = sender.input_sender().clone();
            settings.connect_gtk_xft_dpi_notify(move |_| {
                let _ = s.send(AppMsg::TextScaleChanged);
            });
        }
    }
}

/// Whether the hover floated the peek out too recently for a click to have
/// been aimed at it: the click was meant for what it slid over.
fn just_hovered(at: &std::cell::Cell<Option<std::time::Instant>>) -> bool {
    at.get()
        .is_some_and(|at| at.elapsed() < std::time::Duration::from_millis(500))
}

/// How long the pointer stays off a hovered-open peek before it folds away.
const LEAVE_MS: u64 = 500;

/// Fold a hovered-open peek away once the pointer has been off it, and off
/// the button on its edge, for [`LEAVE_MS`]. A menu open in the panel holds
/// it: a menu is a surface of its own, so opening one reads as the pointer
/// leaving, and the panel once slid away under its own menu. The check
/// comes back while one is open, and folds the panel once it is closed
/// with the pointer still away.
fn watch_peek_leave(widgets: &AppModelWidgets, button: &gtk::Button, sender: &ComponentSender<AppModel>) {
    use std::cell::RefCell;
    use std::rc::Rc;

    let Some(panel) = widgets.peek_split.sidebar() else {
        return;
    };
    let on_panel = gtk::EventControllerMotion::new();
    let on_button = gtk::EventControllerMotion::new();
    let pending: Rc<RefCell<Option<gtk::glib::SourceId>>> = Rc::default();

    // A check LEAVE_MS from now, in place of any already waiting.
    let schedule: Rc<dyn Fn()> = {
        let pending = pending.clone();
        let peek = widgets.peek_split.clone();
        let panel = panel.downgrade();
        let (on_panel, on_button) = (on_panel.clone(), on_button.clone());
        let s = sender.input_sender().clone();
        Rc::new(move || {
            let pending_in = pending.clone();
            let peek = peek.clone();
            let panel = panel.clone();
            let (on_panel, on_button) = (on_panel.clone(), on_button.clone());
            let s = s.clone();
            let id = gtk::glib::timeout_add_local(
                std::time::Duration::from_millis(LEAVE_MS),
                move || {
                    let Some(panel) = panel.upgrade() else {
                        pending_in.take();
                        return gtk::glib::ControlFlow::Break;
                    };
                    if !peek.shows_sidebar() || on_panel.contains_pointer() || on_button.contains_pointer() {
                        pending_in.take();
                        return gtk::glib::ControlFlow::Break;
                    }
                    if has_open_popover(panel.upcast_ref()) {
                        return gtk::glib::ControlFlow::Continue;
                    }
                    pending_in.take();
                    let _ = s.send(AppMsg::SidebarPeekLeft);
                    gtk::glib::ControlFlow::Break
                },
            );
            if let Some(old) = pending.replace(Some(id)) {
                old.remove();
            }
        })
    };
    for motion in [&on_panel, &on_button] {
        let pending = pending.clone();
        motion.connect_enter(move |_, _, _| {
            if let Some(id) = pending.take() {
                id.remove();
            }
        });
        let schedule = schedule.clone();
        motion.connect_leave(move |_| schedule());
    }
    panel.add_controller(on_panel);
    button.add_controller(on_button);
}

/// Whether a menu (any popover) under `widget` is showing.
fn has_open_popover(widget: &gtk::Widget) -> bool {
    let mut child = widget.first_child();
    while let Some(c) = child {
        if (c.is::<gtk::Popover>() && c.is_visible()) || has_open_popover(&c) {
            return true;
        }
        child = c.next_sibling();
    }
    false
}
