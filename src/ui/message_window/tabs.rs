//! One window for every message opened out of the list, with a sidebar that
//! lists them (#835, Settings). The sidebar shows once there are two.

use crate::i18n::i18n;
use crate::ui::context_menu::{hold_for_menu, show_context_menu, MenuEntry};
use crate::ui::keymap::{held_accels, Command, Shortcut};
use adw::prelude::*;
use std::cell::{Cell, RefCell};
use std::rc::{Rc, Weak};

/// What a key of the window does.
type Run = Box<dyn Fn(&Rc<MessageTabs>)>;

const SIDEBAR_MIN: i32 = 200;
const SIDEBAR_MAX: i32 = 300;
/// The least a reader beside the sidebar is worth: narrower, the sidebar
/// slides over it instead.
const READER_BESIDE: i32 = 460;
/// The least window a page takes, whatever it holds.
const PAGE_MIN: (i32, i32) = (360, 294);

/// What the sidebar says of a message.
#[derive(Debug, Clone)]
pub(crate) struct TabHead {
    pub(crate) sender: String,
    pub(crate) subject: String,
}

struct Tab {
    id: u32,
    page: adw::Bin,
    row: gtk::ListBoxRow,
    subject: gtk::Label,
    toggle: gtk::ToggleButton,
    keys: RefCell<Option<gtk::EventControllerKey>>,
    focus: RefCell<Option<Rc<dyn Fn()>>>,
    sidebar: RefCell<Option<Rc<dyn Fn()>>>,
    closed: Box<dyn Fn()>,
}

pub(crate) struct MessageTabs {
    window: adw::Window,
    split: adw::OverlaySplitView,
    breakpoint: adw::Breakpoint,
    stack: gtk::Stack,
    list: gtk::ListBox,
    tabs: RefCell<Vec<Rc<Tab>>>,
    next_id: Cell<u32>,
    /// The sidebar beside the reader, as the user last left it.
    sidebar_wanted: Cell<bool>,
}

impl std::fmt::Debug for MessageTabs {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("MessageTabs")
            .field("open", &self.tabs.borrow().len())
            .finish_non_exhaustive()
    }
}

impl MessageTabs {
    pub(crate) fn new() -> Rc<Self> {
        let window = adw::Window::builder()
            .default_width(980)
            .default_height(820)
            .width_request(PAGE_MIN.0)
            .height_request(PAGE_MIN.1)
            .build();
        let list = gtk::ListBox::new();
        list.add_css_class("navigation-sidebar");
        list.add_css_class("message-tabs");
        list.set_selection_mode(gtk::SelectionMode::Browse);
        let scrolled = gtk::ScrolledWindow::builder()
            .hscrollbar_policy(gtk::PolicyType::Never)
            .vexpand(true)
            .child(&list)
            .build();
        let header = adw::HeaderBar::new();
        header.set_title_widget(Some(&adw::WindowTitle::new(&i18n("Open Messages"), "")));
        let sidebar = adw::ToolbarView::new();
        sidebar.add_top_bar(&header);
        sidebar.set_content(Some(&scrolled));

        let stack = gtk::Stack::new();
        let split = adw::OverlaySplitView::builder()
            .min_sidebar_width(f64::from(SIDEBAR_MIN))
            .max_sidebar_width(f64::from(SIDEBAR_MAX))
            .sidebar_width_fraction(0.28)
            // Shown and hidden by `sync_sidebar` alone.
            .pin_sidebar(true)
            .show_sidebar(false)
            .sidebar(&sidebar)
            .content(&stack)
            .build();
        window.set_content(Some(&split));
        let breakpoint = adw::Breakpoint::new(collapse_below(PAGE_MIN.0));
        breakpoint.add_setter(&split, "collapsed", Some(&true.to_value()));
        window.add_breakpoint(breakpoint.clone());

        let tabs = Rc::new(Self {
            window,
            split,
            breakpoint,
            stack,
            list,
            tabs: RefCell::default(),
            next_id: Cell::new(0),
            sidebar_wanted: Cell::new(true),
        });
        tabs.wire();
        tabs
    }

    fn wire(self: &Rc<Self>) {
        let weak = Rc::downgrade(self);
        self.list.connect_row_selected(move |_, row| {
            if let (Some(tabs), Some(row)) = (weak.upgrade(), row) {
                tabs.show_row(row);
            }
        });
        // The arrow keys move along the list and the keyboard stays there;
        // a click or Enter goes on to the message.
        let weak = Rc::downgrade(self);
        self.list.connect_row_activated(move |_, _| {
            if let Some(tabs) = weak.upgrade() {
                if tabs.split.is_collapsed() {
                    tabs.split.set_show_sidebar(false);
                }
                tabs.focus_page();
            }
        });
        let weak = Rc::downgrade(self);
        self.split.connect_collapsed_notify(move |_| {
            if let Some(tabs) = weak.upgrade() {
                tabs.sync_sidebar();
            }
        });
        let weak = Rc::downgrade(self);
        self.split.connect_show_sidebar_notify(move |split| {
            if let Some(tabs) = weak.upgrade() {
                for tab in tabs.tabs.borrow().iter() {
                    tab.toggle.set_active(split.shows_sidebar());
                    if let Some(changed) = tab.sidebar.borrow().as_ref() {
                        changed();
                    }
                }
            }
        });
        let weak = Rc::downgrade(self);
        self.window.connect_close_request(move |_| {
            if let Some(tabs) = weak.upgrade() {
                let open = tabs.tabs.take();
                for tab in open {
                    tabs.take_keys(&tab);
                    (tab.closed)();
                }
            }
            gtk::glib::Propagation::Proceed
        });
        self.window.add_controller(self.shortcuts());
    }

    /// Captured, so neither a web view nor GTK's own Ctrl+Tab, which moves
    /// the focus, takes them first.
    fn shortcuts(self: &Rc<Self>) -> gtk::ShortcutController {
        let shortcuts = gtk::ShortcutController::new();
        shortcuts.set_scope(gtk::ShortcutScope::Global);
        shortcuts.set_propagation_phase(gtk::PropagationPhase::Capture);
        let add = |keys: &str, run: Run| {
            let weak = Rc::downgrade(self);
            shortcuts.add_shortcut(gtk::Shortcut::new(
                gtk::ShortcutTrigger::parse_string(keys),
                Some(gtk::CallbackAction::new(move |_, _| {
                    if let Some(tabs) = weak.upgrade() {
                        run(&tabs);
                    }
                    gtk::glib::Propagation::Stop
                })),
            ));
        };
        add(
            "<Control>w",
            Box::new(|tabs| {
                if let Some(id) = tabs.selected() {
                    tabs.close(id);
                }
            }),
        );
        add(
            "<Control>Tab|<Control>Page_Down",
            Box::new(|tabs| tabs.step(1)),
        );
        add(
            "<Control><Shift>Tab|<Control><Shift>ISO_Left_Tab|<Control>Page_Up",
            Box::new(|tabs| tabs.step(-1)),
        );
        // The main window's key for its sidebar.
        let sidebar = held_accels(Shortcut::Run(Command::Sidebar)).join("|");
        if !sidebar.is_empty() {
            add(&sidebar, Box::new(|tabs| tabs.toggle_sidebar()));
        }
        for n in 1..=9usize {
            add(
                &format!("<Alt>{n}"),
                Box::new(move |tabs| {
                    let id = tabs.tabs.borrow().get(n - 1).map(|t| t.id);
                    if let Some(id) = id {
                        tabs.select(id);
                        tabs.focus_page();
                    }
                }),
            );
        }
        shortcuts
    }

    pub(super) fn window(&self) -> &adw::Window {
        &self.window
    }

    /// The window itself, for the app to place and present.
    pub(crate) fn toplevel(&self) -> &adw::Window {
        &self.window
    }

    /// The window holds a message. Without one it has been closed, and the
    /// next message opens another.
    pub(crate) fn is_open(&self) -> bool {
        !self.tabs.borrow().is_empty()
    }

    pub(super) fn add(self: &Rc<Self>, head: TabHead, closed: Box<dyn Fn()>) -> u32 {
        let id = self.next_id.get();
        self.next_id.set(id + 1);
        let page = adw::Bin::new();
        self.stack.add_child(&page);
        let (row, subject) = self.build_row(id, &head);
        let toggle = gtk::ToggleButton::builder()
            .icon_name("sidebar-show-symbolic")
            .tooltip_text(i18n("Toggle sidebar"))
            .active(self.split.shows_sidebar())
            .build();
        toggle.add_css_class("flat");
        let weak = Rc::downgrade(self);
        // `clicked`, not `toggled`: the button also follows the sidebar.
        toggle.connect_clicked(move |_| {
            if let Some(tabs) = weak.upgrade() {
                tabs.toggle_sidebar();
            }
        });
        self.tabs.borrow_mut().push(Rc::new(Tab {
            id,
            page,
            row: row.clone(),
            subject,
            toggle,
            keys: RefCell::default(),
            focus: RefCell::default(),
            sidebar: RefCell::default(),
            closed,
        }));
        self.list.append(&row);
        self.sync_sidebar_once_sized();
        id
    }

    /// The message's row: who it is from over its subject, and a button to
    /// close it. The middle button closes it too, as on a browser's tab.
    fn build_row(self: &Rc<Self>, id: u32, head: &TabHead) -> (gtk::ListBoxRow, gtk::Label) {
        let label = |text: &str| {
            gtk::Label::builder()
                .label(text)
                .xalign(0.0)
                .ellipsize(gtk::pango::EllipsizeMode::End)
                .build()
        };
        let sender = label(&head.sender);
        sender.add_css_class("heading");
        let subject = label(&head.subject);
        subject.add_css_class("message-tab-subject");
        let text = gtk::Box::new(gtk::Orientation::Vertical, 2);
        text.set_hexpand(true);
        text.set_valign(gtk::Align::Center);
        text.append(&sender);
        text.append(&subject);
        let close = gtk::Button::builder()
            .icon_name("window-close-symbolic")
            .tooltip_text(i18n("Close"))
            .valign(gtk::Align::Center)
            .build();
        for class in ["flat", "circular", "message-tab-close"] {
            close.add_css_class(class);
        }
        let weak = Rc::downgrade(self);
        close.connect_clicked(move |_| close_in(&weak, id));
        let line = gtk::Box::new(gtk::Orientation::Horizontal, 6);
        line.append(&text);
        line.append(&close);
        let row = gtk::ListBoxRow::builder().child(&line).build();
        // The whole subject, when the row has no room for it.
        let shown = subject.clone();
        row.set_has_tooltip(true);
        row.connect_query_tooltip(move |_, _, _, _, tooltip| {
            tooltip.set_text(Some(&shown.label()));
            shown.layout().is_ellipsized()
        });

        let middle = gtk::GestureClick::builder()
            .button(gtk::gdk::BUTTON_MIDDLE)
            .build();
        let weak = Rc::downgrade(self);
        middle.connect_released(move |_, _, _, _| close_in(&weak, id));
        row.add_controller(middle);

        let right = gtk::GestureClick::builder()
            .button(gtk::gdk::BUTTON_SECONDARY)
            .build();
        let weak = Rc::downgrade(self);
        right.connect_pressed(move |gesture, _, x, y| {
            if let (Some(tabs), Some(row)) = (weak.upgrade(), gesture.widget()) {
                tabs.show_menu(id, &row, x, y);
            }
        });
        hold_for_menu(&row, &right);
        row.add_controller(right);
        (row, subject)
    }

    fn show_menu(self: &Rc<Self>, id: u32, row: &gtk::Widget, x: f64, y: f64) {
        let weak = Rc::downgrade(self);
        let mut entries = vec![MenuEntry::new(i18n("Close"), move || close_in(&weak, id))];
        if self.tabs.borrow().len() > 1 {
            let weak = Rc::downgrade(self);
            entries.push(MenuEntry::new(i18n("Close Others"), move || {
                if let Some(tabs) = weak.upgrade() {
                    tabs.close_others(id);
                }
            }));
        }
        show_context_menu(row, x, y, vec![entries]);
    }

    fn tab(&self, id: u32) -> Option<Rc<Tab>> {
        self.tabs.borrow().iter().find(|t| t.id == id).cloned()
    }

    pub(super) fn selected(&self) -> Option<u32> {
        let row = self.list.selected_row()?;
        self.tabs
            .borrow()
            .iter()
            .find(|t| t.row == row)
            .map(|t| t.id)
    }

    pub(super) fn select(&self, id: u32) {
        if let Some(tab) = self.tab(id) {
            self.list.select_row(Some(&tab.row));
        }
    }

    /// The selected row's message comes on screen.
    fn show_row(&self, row: &gtk::ListBoxRow) {
        let tab = self.tabs.borrow().iter().find(|t| t.row == *row).cloned();
        if let Some(tab) = tab {
            self.stack.set_visible_child(&tab.page);
            self.window.set_title(Some(&tab.subject.label()));
            self.fit();
        }
    }

    fn focus_page(&self) {
        let focus = self
            .selected()
            .and_then(|id| self.tab(id))
            .and_then(|t| t.focus.borrow().clone());
        if let Some(focus) = focus {
            focus();
        }
    }

    /// The next message (1) or the one before (-1), around the ends.
    fn step(&self, by: i32) {
        let ids: Vec<u32> = self.tabs.borrow().iter().map(|t| t.id).collect();
        let at = self
            .selected()
            .and_then(|id| ids.iter().position(|i| *i == id));
        if let Some(id) = at.and_then(|at| stepped(at, by, ids.len())) {
            self.select(ids[id]);
            self.focus_page();
        }
    }

    pub(super) fn close(&self, id: u32) {
        let Some(tab) = self.tab(id) else { return };
        // The last one takes the window with it, and the window's closing
        // answers for it.
        if self.tabs.borrow().len() == 1 {
            self.window.close();
            return;
        }
        let was_selected = self.selected() == Some(id);
        let next = {
            let mut tabs = self.tabs.borrow_mut();
            let at = tabs.iter().position(|t| t.id == id).unwrap_or(0);
            tabs.remove(at);
            after_close(at, tabs.len()).map(|i| tabs[i].id)
        };
        if let Some(next) = next.filter(|_| was_selected) {
            self.select(next);
            self.focus_page();
        }
        self.take_keys(&tab);
        self.list.remove(&tab.row);
        self.stack.remove(&tab.page);
        self.sync_sidebar();
        (tab.closed)();
    }

    fn close_others(&self, id: u32) {
        self.select(id);
        let others: Vec<u32> = self
            .tabs
            .borrow()
            .iter()
            .map(|t| t.id)
            .filter(|t| *t != id)
            .collect();
        for other in others {
            self.close(other);
        }
    }

    fn take_keys(&self, tab: &Tab) {
        if let Some(keys) = tab.keys.take() {
            self.window.remove_controller(&keys);
        }
    }

    pub(super) fn set_page(self: &Rc<Self>, id: u32, page: &gtk::Widget) {
        let Some(tab) = self.tab(id) else { return };
        tab.page.set_child(Some(page));
        let weak = Rc::downgrade(self);
        page.connect_width_request_notify(move |_| {
            if let Some(tabs) = weak.upgrade() {
                tabs.fit();
            }
        });
        self.fit();
    }

    pub(super) fn set_subject(&self, id: u32, subject: &str) {
        let Some(tab) = self.tab(id) else { return };
        tab.subject.set_label(subject);
        if self.selected() == Some(id) {
            self.window.set_title(Some(subject));
        }
    }

    pub(super) fn add_keys(&self, id: u32, keys: gtk::EventControllerKey) {
        if let Some(tab) = self.tab(id) {
            self.window.add_controller(keys.clone());
            tab.keys.replace(Some(keys));
        }
    }

    pub(super) fn on_focus(&self, id: u32, focus: Rc<dyn Fn()>) {
        if let Some(tab) = self.tab(id) {
            tab.focus.replace(Some(focus));
        }
    }

    pub(super) fn on_sidebar(&self, id: u32, changed: Rc<dyn Fn()>) {
        if let Some(tab) = self.tab(id) {
            tab.sidebar.replace(Some(changed));
        }
    }

    pub(super) fn sidebar_button(&self, id: u32) -> Option<gtk::ToggleButton> {
        self.tab(id).map(|t| t.toggle.clone())
    }

    fn toggle_sidebar(&self) {
        if self.tabs.borrow().len() < 2 {
            return;
        }
        let show = !self.split.shows_sidebar();
        if !self.split.is_collapsed() {
            self.sidebar_wanted.set(show);
        }
        self.split.set_show_sidebar(show);
    }

    /// `sync_sidebar`, held back while the window has no size yet: messages
    /// opened together with it would slide the sidebar in from nowhere, and
    /// Adwaita then works out impossible widths.
    fn sync_sidebar_once_sized(self: &Rc<Self>) {
        if self.split.width() > 0 || !self.window.is_visible() {
            self.sync_sidebar();
            return;
        }
        let weak = Rc::downgrade(self);
        self.split.add_tick_callback(move |split, _| {
            if split.width() == 0 {
                return gtk::glib::ControlFlow::Continue;
            }
            if let Some(tabs) = weak.upgrade() {
                tabs.sync_sidebar();
            }
            gtk::glib::ControlFlow::Break
        });
    }

    /// The sidebar is there for two messages or more: beside the reader
    /// unless the user put it away, over it only when asked for.
    fn sync_sidebar(&self) {
        let several = self.tabs.borrow().len() > 1;
        self.split.set_enable_show_gesture(several);
        let beside = !self.split.is_collapsed() && self.sidebar_wanted.get();
        self.split.set_show_sidebar(several && beside);
        for tab in self.tabs.borrow().iter() {
            tab.toggle.set_visible(several);
            tab.toggle.set_active(self.split.shows_sidebar());
        }
    }

    /// With breakpoints a window's minimum width is its own size request,
    /// not its content's: keep it, and the width the sidebar folds at, at
    /// what the page on show needs.
    fn fit(&self) {
        let page = self
            .selected()
            .and_then(|id| self.tab(id))
            .and_then(|t| t.page.child())
            .map_or(0, |p| p.width_request());
        self.window
            .set_size_request(page.max(PAGE_MIN.0), PAGE_MIN.1);
        self.breakpoint.set_condition(Some(&collapse_below(page)));
    }
}

fn close_in(tabs: &Weak<MessageTabs>, id: u32) {
    if let Some(tabs) = tabs.upgrade() {
        tabs.close(id);
    }
}

/// The window width under which the sidebar no longer fits beside a page
/// that needs `page`.
fn collapse_below(page: i32) -> adw::BreakpointCondition {
    adw::BreakpointCondition::new_length(
        adw::BreakpointConditionLengthType::MaxWidth,
        f64::from(page.max(READER_BESIDE) + SIDEBAR_MAX),
        adw::LengthUnit::Px,
    )
}

/// The place `by` steps from `at` among `len`, around the ends; `None` when
/// there is nowhere else to go.
fn stepped(at: usize, by: i32, len: usize) -> Option<usize> {
    if len < 2 {
        return None;
    }
    let len = i32::try_from(len).ok()?;
    let to = (i32::try_from(at).ok()? + by).rem_euclid(len);
    usize::try_from(to).ok()
}

/// What is shown once the one at `at` is gone and `left` remain: the one
/// that takes its place, or the new last.
fn after_close(at: usize, left: usize) -> Option<usize> {
    (left > 0).then(|| at.min(left - 1))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stepping_goes_around_the_ends() {
        assert_eq!(stepped(0, 1, 3), Some(1));
        assert_eq!(stepped(2, 1, 3), Some(0));
        assert_eq!(stepped(0, -1, 3), Some(2));
        assert_eq!(stepped(0, 1, 1), None);
        assert_eq!(stepped(0, 1, 0), None);
    }

    #[test]
    fn closing_shows_the_next_or_the_new_last() {
        assert_eq!(after_close(0, 2), Some(0));
        assert_eq!(after_close(1, 2), Some(1));
        assert_eq!(after_close(2, 2), Some(1));
        assert_eq!(after_close(0, 0), None);
    }
}
