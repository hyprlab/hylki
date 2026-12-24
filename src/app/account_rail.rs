//! The account rail (Settings → Sidebar, main menu → Layout): a fixed strip
//! of account circles beside the sidebar, which then lists one account, or
//! the unified views, at a time.

use adw::prelude::*;
use relm4::prelude::*;

use crate::ui::preferences::PrefInput;

use super::model::AppModel;
use super::sidebar_peek::SIDEBAR_RAIL_WIDTH;

/// The expanded sidebar's width without the rail, at a text scale of 1.0.
pub(super) const SIDEBAR_WIDTH: f64 = 256.0;

/// The header's column over the account rail (see
/// `set_sidebar_header_compact`): a rail-wide box for Refresh, then the
/// rail's dividing line, then the window's controls when the desktop puts
/// them on the left. The header's own would come first and push the column
/// off the rail (#770); here they sit left of the title, as they do without
/// the rail.
pub(super) fn rail_head() -> gtk::Box {
    let head = gtk::Box::new(gtk::Orientation::Horizontal, 0);
    head.add_css_class("account-rail-head");
    let column = gtk::Box::new(gtk::Orientation::Horizontal, 0);
    column.set_size_request(crate::ui::sidebar::ACCOUNT_RAIL_WIDTH, -1);
    column.set_hexpand(false);
    head.append(&column);
    let line = gtk::Separator::new(gtk::Orientation::Vertical);
    line.add_css_class("account-rail-sep");
    head.append(&line);
    let controls = gtk::WindowControls::new(gtk::PackType::Start);
    controls.set_valign(gtk::Align::Center);
    // The header box's spacing, which the line would otherwise touch.
    controls.set_margin_start(6);
    controls
        .bind_property("empty", &controls, "visible")
        .invert_boolean()
        .sync_create()
        .build();
    head.append(&controls);
    head
}

/// The text size against GTK's 96 dpi, as libadwaita's `sp` unit counts it.
pub(super) fn text_factor() -> f64 {
    gtk::Settings::default()
        .map(|s| s.gtk_xft_dpi())
        .filter(|dpi| *dpi > 0)
        .map_or(1.0, |dpi| f64::from(dpi) / (96.0 * 1024.0))
}

impl AppModel {
    /// Whether the rail is drawn: the setting, in and out of Focus Mode,
    /// which keeps the layout the user has.
    pub(super) fn account_rail_now(&self) -> bool {
        self.account_rail
    }

    /// Whether the headers have a column over the rail: not while Refresh
    /// is at the rail's foot (#780), when the rail runs up beside them (the
    /// sidebar's `place_strip`).
    pub(super) fn rail_column(&self) -> bool {
        self.account_rail_now() && !self.refresh_bottom
    }

    /// The headers' Refresh, docked and floating, goes while the rail has
    /// one at its foot.
    pub(super) fn show_header_refresh(&self) {
        let shown = !self.account_rail_now() || self.rail_column();
        self.sidebar_refresh.set_visible(shown);
        if let Some((_, refresh)) = &self.peek_header {
            refresh.set_visible(shown);
        }
    }

    /// The expanded sidebar's usual width, in pixels, and the least its
    /// edge is dragged to (#769). The split views measure in pixels because
    /// the rail's strip is a fixed 64 of them: libadwaita's default unit
    /// follows the text size, and at a text scale under 1.0 squeezed the
    /// collapsed sidebar below the strip. The folders' share still follows
    /// the text; the rail takes its width on top of it.
    pub(super) fn usual_sidebar_width(&self) -> f64 {
        let extra = if self.account_rail_now() {
            f64::from(crate::ui::sidebar::ACCOUNT_RAIL_WIDTH)
        } else {
            0.0
        };
        (SIDEBAR_WIDTH * text_factor()).round() + extra
    }

    /// The expanded sidebar's width: the usual one, plus what its edge was
    /// dragged out by. It stays the same whatever the window's width: below
    /// the width that leaves the panes their room beside it, the sidebar
    /// goes to its rail instead (see `follow_content_floor`).
    pub(super) fn sidebar_width(&self) -> f64 {
        self.usual_sidebar_width() + self.sidebar_extra.get()
    }

    /// The floating sidebar's width: the docked one's, so pinning it open
    /// moves nothing, but the usual one in the phone layout, where a wider
    /// drawer would cover the page it opens over.
    pub(super) fn peek_sidebar_width(&self) -> f64 {
        if self.phone.on {
            self.usual_sidebar_width()
        } else {
            self.sidebar_width()
        }
    }

    /// The width of Magic Focus Mode's sidebar, which always has the rail:
    /// the docked one's otherwise, or the usual one in the phone layout.
    pub(super) fn magic_sidebar_width(&self) -> i32 {
        let folders = (SIDEBAR_WIDTH * text_factor()).round();
        let extra = if self.phone.on { 0.0 } else { self.sidebar_extra.get() };
        (folders + extra) as i32 + crate::ui::sidebar::ACCOUNT_RAIL_WIDTH
    }

    /// Size the floating sidebar.
    pub(super) fn apply_peek_width(&self) {
        self.size_magic_sidebar();
        if let Some(peek) = &self.peek_split {
            let width = self.peek_sidebar_width();
            peek.set_min_sidebar_width(width);
            peek.set_max_sidebar_width(width);
        }
    }

    /// Size the docked sidebar, collapsed or not, and the floating one.
    pub(super) fn apply_sidebar_widths(&self) {
        self.apply_peek_width();
        let width = if self.docked_rail() {
            SIDEBAR_RAIL_WIDTH
        } else {
            self.sidebar_width()
        };
        if let Some(split) = &self.sidebar_split {
            split.set_min_sidebar_width(width);
            split.set_max_sidebar_width(width);
        }
    }

    /// The setting changed, in Settings or the main menu.
    pub(super) fn on_account_rail_pref(&mut self, on: bool) {
        if pref!(self.account_rail = on) {
            self.apply_sidebar_widths();
            self.compact_sidebar_header(self.docked_rail());
            self.show_header_refresh();
            self.rebuild_sidebar();
        }
        // Both places that offer the switch stay in step; the menu's
        // Classic Layout is the rail off.
        if self
            .account_rail_action
            .state()
            .and_then(|v| v.get::<bool>())
            != Some(!on)
        {
            self.account_rail_action.set_state(&(!on).to_variant());
        }
        if let Some(p) = &self.prefs {
            p.emit(PrefInput::SetAccountRail(on));
        }
    }

    /// Whether the accounts can be hidden (Show Accounts): only with a
    /// unified section to work from.
    pub(super) fn show_accounts_allowed(&self) -> bool {
        self.has_unified_section()
    }

    /// Whether the sidebar has a unified section: more than one account,
    /// and a unified row switched on.
    pub(super) fn has_unified_section(&self) -> bool {
        self.unified_on()
            && (self.show_unified_pref || !self.unified_kinds_listed().listed().is_empty())
    }

    /// Whether the accounts are shown: the setting, unless hiding them
    /// would leave nothing to work from.
    pub(super) fn show_accounts_now(&self) -> bool {
        self.show_accounts || !self.show_accounts_allowed()
    }

    /// Grey Show Accounts out, in the main menu and Settings, while the
    /// accounts cannot be hidden.
    pub(super) fn sync_show_accounts_allowed(&self) {
        let allowed = self.show_accounts_allowed();
        if self.show_accounts_action.is_enabled() != allowed {
            self.show_accounts_action.set_enabled(allowed);
        }
        if let Some(p) = &self.prefs {
            p.emit(PrefInput::SetShowAccountsAllowed(allowed));
            // The Unified group's rows, greyed out with one account.
            p.emit(PrefInput::SetUnifiedAvailable(self.unified_accounts()));
        }
    }
}
