//! Left pane: an optional "All Inboxes" (unified) row, then one section per
//! account. Each account has a colored avatar circle + header button (chevron
//! on the right) and an animated `gtk::Revealer` holding its folder list, so
//! expanding/collapsing slides smoothly. Exactly one thing is selected across
//! the unified row and all account folder lists.
//!
//! Account order is managed in the Accounts window, not here; folder order is
//! set here (a folder dragged between its siblings) and handed to the app to keep, which sends it back in `SectionData`. Collapse state is
//! owned by the app (persisted); collapse is animated locally and reported for
//! persistence WITHOUT a full rebuild (which would interrupt the animation).

use std::collections::{HashMap, HashSet};

use adw::prelude::*;
use relm4::prelude::*;

use crate::i18n::{i18n, i18n_f, i18n_noop, ni18n_f};
use crate::models::{Account, Folder, FolderHierarchy, FolderKind};
use crate::ui::context_menu::{show_context_menu, show_context_menu_with_header, MenuEntry};

mod account_favorites;
mod account_rail;
mod account_section;
mod button_hover;
mod calendar_view;
mod contacts_view;
mod contents;
mod dnd;
mod fold_counts;
mod holo_icon;
mod holo_label;
pub(crate) use holo_icon::{holo_came, holo_comes, holo_icon_pauses};
mod menus;
mod messages;
mod open_state;
mod picks;
mod rail;
mod rail_lists;
mod rebuild;
mod refresh;
mod selection;
mod settings_menu;
mod totals;
mod tree;
mod types;
mod unified;
mod unified_ring;
mod update;
mod widgets;

pub(crate) use account_rail::{RailScope, ACCOUNT_RAIL_WIDTH};
pub(crate) use button_hover::on_sidebar_button_rest;
pub(crate) use settings_menu::OwnPage;
pub(crate) use messages::{CtxAction, SidebarInput, SidebarOutput, TagUnread};
pub(crate) use tree::{
    container_ancestors, folder_depth, order_folders, placed_run, TREE_EXPANDER_WIDTH,
};
pub(crate) use types::kind_label;
use types::{InboxRef, KindWidgets, SectionWidgets, UnifiedRow};
pub(crate) use types::{
    SectionData, Sel, SidebarInit, Slot, SmartRow, StartTarget, UnifiedFolderRef,
};
pub(crate) use widgets::{account_initials, build_unified_sub_row, pin_icon_size};

pub(crate) struct Sidebar {
    /// Last sections received, in display order.
    sections: Vec<SectionData>,
    /// Whether to show the unified "All Inboxes" row.
    show_unified: bool,
    /// Whether there is a unified section: more than one account and
    /// Settings → Sidebar → Unified → Show unified section. Without it the
    /// account rail has no Inboxes button.
    unified_on: bool,
    /// Whether the collapsed-up "All Inboxes" row wears its total-unread chip
    /// (while expanded, the per-inbox sub-list carries the counts instead).
    unified_chips: crate::config::UnifiedChips,
    /// Whether the disclosure chevrons LEAD their rows (Settings: Chevron
    /// placement). Off restores the classic trailing position.
    chevrons_left: bool,
    /// Whether a click anywhere on an account's header folds it (Settings →
    /// Sidebar); off, its chevron or a double click does.
    account_click_folds: bool,
    /// Icon rail: a dot for unread mail in place of the count.
    rail_dots: bool,
    /// Whether each folder row shows how many messages it holds beside
    /// its unread chip (#720, Settings → Sidebar).
    message_totals: bool,
    /// Whether Trash and Junk wear unread chips (Settings → Sidebar); off,
    /// like Sent, they wear none.
    trash_junk_unread: bool,
    /// Whether the New Message button is drawn (#750); off, the message
    /// list header's + takes its place.
    compose_button: bool,
    /// Whether the account rail has Refresh at its foot, above Settings,
    /// rather than at the top (#780).
    refresh_bottom: bool,
    /// Whether a long press on a strip item lists its folders under it
    /// (Settings → Sidebar), as the classic rail does; see `rail_lists`.
    rail_hold_lists: bool,
    /// The strip items whose folders are listed under them, for the
    /// session.
    rail_lists_open: HashSet<RailScope>,
    /// The accounts whose custom folders under their strip item show as
    /// they do not in the sidebar (`custom_expanded`).
    rail_custom_flip: HashSet<u32>,
    /// Those lists' rows, as last built, and the counts on them.
    rail_list_rows: Vec<(rail_lists::RailListItem, gtk::ListBoxRow)>,
    rail_list_badges: Vec<((u32, u32), gtk::Label)>,
    /// The Folders row's count of the folders it hides, and which.
    rail_list_heading_badges: Vec<(gtk::Label, Vec<(u32, u32)>)>,
    /// Whether the header's height is being followed (see `place_strip`).
    header_watched: bool,
    /// Icon rail: the sections that fold up by themselves when the sidebar
    /// collapses (Settings → Sidebar → Icon rail).
    rail_fold: crate::config::RailFold,
    /// Per-account widgets, rebuilt on each SetContents.
    revealers: HashMap<u32, gtk::Revealer>,
    chevrons: HashMap<u32, gtk::Image>,
    folder_lists: HashMap<u32, gtk::ListBox>,
    /// Per-account list box holding just the custom (user-created) folders, shown
    /// under a collapsible "Folders" section. Selection indices into these are
    /// offset past the account's essential folders.
    custom_folder_lists: HashMap<u32, gtk::ListBox>,
    /// Per-account custom folders, in row order, for tree-visibility math.
    custom_folders: HashMap<u32, Vec<Folder>>,
    /// Collapsed tree nodes per account (paths), mirrored from SectionData and
    /// flipped locally as chevrons are clicked (#51).
    tree_collapsed: HashMap<u32, std::collections::HashSet<String>>,
    /// Each parent row's expander image, for flipping without a rebuild.
    tree_chevrons: HashMap<(u32, String), gtk::Image>,
    /// Per-account custom-row revealers (row order), for animated tree
    /// collapse/expand.
    tree_row_revealers: HashMap<u32, Vec<gtk::Revealer>>,
    /// The folders inside the Inbox, listed under its row (#345): each
    /// account's main-list folders in row order, and the revealers of the
    /// nested ones by row.
    main_folders: HashMap<u32, Vec<Folder>>,
    main_row_revealers: HashMap<u32, HashMap<usize, gtk::Revealer>>,
    /// The rebuild freeze-frame Picture and its pending lift timer.
    freeze_frame: Option<gtk::Picture>,
    freeze_timer: std::rc::Rc<std::cell::RefCell<Option<gtk::glib::SourceId>>>,
    /// The freeze-frame's fade during a rail toggle (see `rebuild_normal`).
    freeze_fade: std::rc::Rc<std::cell::RefCell<Option<adw::TimedAnimation>>>,
    /// The rail state the rows on screen were built for, so a rebuild can
    /// tell a full ↔ rail toggle from an in-place refresh.
    built_collapsed: bool,
    /// The "Folders" section revealer and its chevron, per account.
    custom_revealers: HashMap<u32, gtk::Revealer>,
    custom_chevrons: HashMap<u32, gtk::Image>,
    /// The unified-row list box (one row), when shown.
    unified_list: Option<gtk::ListBox>,
    /// The pinned footer's single list box (Contacts + Attachments rows),
    /// for selection management.
    footer_list: Option<gtk::ListBox>,
    /// The address books and groups the Contacts row lists.
    contact_tree: Option<crate::ui::contacts_page::ContactTree>,
    /// That list's rows, by the scope each picks; shared with its
    /// selection handler.
    tree_rows: std::rc::Rc<
        std::cell::RefCell<Vec<(crate::ui::contacts_page::ContactScope, gtk::ListBoxRow)>>,
    >,
    attachments_row: Option<gtk::ListBoxRow>,
    /// The footer's Calendar row, when shown.
    calendar_row: Option<gtk::ListBoxRow>,
    /// The footer's Contacts row, when Contacts is placed there.
    contacts_row: Option<gtk::ListBoxRow>,
    /// The sidebar's own Refresh (see `refresh`): its icon/spinner stack
    /// and the spinner.
    sync_stack: Option<gtk::Stack>,
    sync_spinner: Option<gtk::Spinner>,
    /// Whether any account is syncing (drives the refresh spinner).
    busy: bool,
    /// Whether the network is down (turns the refresh button orange).
    offline: bool,
    /// The rail's refresh button, for its offline face.
    sync_button: Option<gtk::Button>,
    /// The "Outbox" row list box (one row), while anything is queued.
    outbox_list: Option<gtk::ListBox>,
    /// Display-wide provider holding each account's avatar color rules.
    color_provider: crate::ui::DisplayCss,
    selected: Sel,
    /// Icon-only mode: hide all text, show just icons and account pills.
    collapsed: bool,
    /// Set while rows are selected *programmatically* (restoring after a
    /// rebuild, following the app's navigation): the list boxes' selection
    /// signals then stay silent. Otherwise a signal-driven input would be
    /// queued and judged against a selection that has since moved on — two
    /// programmatic selections in a row used to oscillate forever through
    /// the app that way.
    quiet: std::rc::Rc<std::cell::Cell<bool>>,
    /// See `SidebarInit::mirror`.
    mirror: bool,
    /// Whether the widgets both instances are lent (the gallery's controls,
    /// the modules' searches) belong in this one: the docked sidebar's
    /// unless the peek panel is open over it (see `calendar_view`).
    holds_modules: bool,
    /// The launch view still to be picked (#256): kept until the account
    /// it names has its folders listed, then taken by the first pick.
    start: Option<StartTarget>,
    /// The launch view's account is listed with no folders yet, and the
    /// wait for them is running (#642).
    start_wait: bool,
    /// The view to pick again, and announce, once its account is listed
    /// again: the app dropped what it showed when the accounts reconnected
    /// (an account saved), while this list still showed it selected. The
    /// account is held by address: ids follow the account order, which a
    /// removal shifts.
    reannounce: Option<(Sel, Option<String>)>,
    /// Whether the "Attachments" row is shown (in the pinned footer).
    show_attachments: bool,
    /// Whether the "Calendar" row is shown (in the pinned footer).
    show_calendar: bool,
    /// How many messages are waiting in the Outbox across all accounts. The row
    /// only exists while this is non-zero — an empty Outbox is the normal state
    /// and does not deserve permanent furniture.
    outbox_count: u32,
    /// Total unread across all inboxes, for the "All Inboxes" badge.
    unified_unread: u32,
    /// The folders whose unread count is new since last looked at, while
    /// "Highlight only new unread mail" is on (#343); `None` when it is off.
    fresh: Option<std::collections::HashSet<(u32, u32)>>,
    /// Unread badge labels by (account_id, folder_id), updated in place.
    folder_badges: HashMap<(u32, u32), gtk::Label>,
    /// The Folders heading's unread chip by account, shown while the
    /// heading is folded (#722).
    heading_badges: HashMap<u32, gtk::Label>,
    /// Message total labels by (account_id, folder_id) (#720), the same
    /// way: a folder can be on several rows (its account, a unified row,
    /// Favorites, Filters).
    folder_totals: HashMap<(u32, u32), Vec<gtk::Label>>,
    /// The unified headers' total labels (#720), each with the folders it
    /// adds up.
    header_totals: Vec<(gtk::Label, Vec<(u32, u32)>)>,
    /// The "All Inboxes" unread badge label, when shown.
    unified_badge: Option<gtk::Label>,
    /// Whether the "All Inboxes" per-account inbox sub-list is expanded.
    unified_expanded: bool,
    unified_revealer: Option<gtk::Revealer>,
    unified_chevron: Option<gtk::Image>,
    unified_inbox_list: Option<gtk::ListBox>,
    /// Per-account inboxes shown under "All Inboxes", in sub-list row order.
    unified_inboxes: Vec<InboxRef>,
    /// Unread badges for the sub-list rows, by (account_id, inbox folder_id).
    unified_inbox_badges: HashMap<(u32, u32), gtk::Label>,
    /// The filtered folders listed in the unified section, in row order.
    unified_folders: Vec<UnifiedFolderRef>,
    /// Whether the unified "Filtered Folders" section is open.
    unified_folders_expanded: bool,
    /// The favorite folders (#367), in the order they were added.
    favorite_folders: Vec<UnifiedFolderRef>,
    favorites_expanded: bool,
    /// The smart folders (#417) as (id, name), in their saved order, with
    /// each one's unread count and the badge showing it.
    smart_folders: Vec<SmartRow>,
    smart_expanded: bool,
    /// Whether the Contacts row's address books are shown.
    contacts_expanded: bool,
    /// The accounts and books folded under it, by key.
    contacts_folded: HashSet<String>,
    /// Its rows that fold, and the carets that fold them.
    contact_layout: Vec<crate::ui::contact_tree::TreeRow>,
    contact_chevrons: Vec<(String, gtk::Image)>,
    smart_unread: HashMap<String, u32>,
    smart_badges: HashMap<String, gtk::Label>,
    /// The rows of every Filtered Folders section (the unified one and each
    /// account's own), in row order, with the sections' widgets and badges.
    filtered_rows: HashMap<Slot, Vec<UnifiedFolderRef>>,
    filtered_badges: HashMap<Slot, HashMap<(u32, u32), gtk::Label>>,
    /// Inbox unread badge overlaid on each account's avatar circle, shown only
    /// while that account's section is collapsed (its Inbox row — and normal
    /// chip — is then hidden inside the revealer). Keyed by account_id.
    account_circle_badges: HashMap<u32, gtk::Label>,
    /// The tags (#71), listed in the unified Tags section and in each
    /// account's own; the sections exist only while there is a tag.
    tags: Vec<crate::config::Tag>,
    /// Whether the unified "Tags" section is open.
    tags_expanded: bool,
    tag_sections: HashMap<Slot, SectionWidgets>,
    /// Each account's own Favorites while there is no unified section
    /// (`build_account_favorites`), the chips of its rows, and the
    /// accounts whose list is folded this session.
    favorite_sections: HashMap<u32, SectionWidgets>,
    favorite_badges: HashMap<(u32, u32), gtk::Label>,
    favorites_folded: HashSet<u32>,
    /// Each tag row's unread mail (#717), and the chips that show it.
    tag_unread: TagUnread,
    tag_badges: HashMap<(Option<u32>, String), gtk::Label>,
    /// The rail's own open states: anything opened or folded while the
    /// sidebar is the icon rail lands here, the saved state untouched, so
    /// the full sidebar comes back as it was left. Cleared whenever the
    /// sidebar changes width. An item absent here shows its saved state —
    /// or folded, when "Fold up expanded items" covers it.
    rail_open: HashMap<UnifiedRow, bool>,
    rail_open_accounts: HashMap<u32, bool>,
    /// The rail avatar clicked last and when, to tell a double click.
    rail_last_click: Option<(u32, std::time::Instant)>,
    /// Which unified Starred / Sent / Drafts rows are shown, whether their
    /// account lists are open, and their widgets.
    unified_kinds: crate::config::UnifiedKinds,
    kind_expanded: HashMap<FolderKind, bool>,
    kind_widgets: HashMap<UnifiedRow, KindWidgets>,
    /// Whether the account sections are shown at all.
    show_accounts: bool,
    /// The account rail (see `account_rail`): what it has picked, the
    /// pick whose view has yet to come through, and the view last open
    /// under each of its items.
    account_rail: bool,
    /// See `SidebarInput::SetGlass`, and what the app last said of the two
    /// settings it overrides: the rail, and Refresh at the rail's foot.
    glass: bool,
    /// Whether the rail has Holo Mode's button: not with the mode turned off
    /// in Settings.
    holo_shown: bool,
    rail_asked: (bool, bool),
    rail_scope: RailScope,
    rail_pending: Option<RailScope>,
    rail_last: HashMap<RailScope, Sel>,
    /// Contacts is open beside the account rail, and the sidebar lists its
    /// address books in place of the mail (see `contacts_view`); and
    /// which of Contacts and the calendar the last build drew.
    contacts_view: bool,
    contacts_drawn: (bool, Option<Sel>),
    /// The calendar is open beside the account rail, and the sidebar lists
    /// the calendars (see `calendar_view`): the calendar page's list for
    /// this sidebar, and the buttons for its foot.
    calendar_view: bool,
    calendar_list: Option<gtk::Widget>,
    calendar_foot: Option<gtk::Widget>,
    /// The same for the attachments gallery: its footer's controls, and
    /// its status for the foot (the docked sidebar's alone).
    attachments_view: bool,
    attachments_panel: Option<gtk::Widget>,
    attachments_foot: Option<gtk::Widget>,
    /// Each module's search, at the top of its sidebar: Contacts', the
    /// calendar's, the gallery's.
    module_search: Vec<(Sel, gtk::Widget)>,
    /// The strip's widgets of the last build: its list, each item's row,
    /// and the counts on them.
    rail_list: Option<gtk::ListBox>,
    rail_rows: Vec<(RailScope, gtk::ListBoxRow)>,
    rail_badges: HashMap<u32, gtk::Label>,
    rail_unified_badge: Option<gtk::Label>,
    rail_outbox_badge: Option<gtk::Label>,
    /// Where the Filters, Tags, Favorites and Contacts sections sit.
    filtered_placement: crate::config::SectionPlacement,
    tags_placement: crate::config::SectionPlacement,
    favorites_placement: crate::config::SectionPlacement,
    contacts_placement: crate::config::SectionPlacement,
    /// The update indicator's tooltip while an update is pending (see
    /// `update`).
    update: Option<String>,
}

#[relm4::component(pub(crate))]
impl Component for Sidebar {
    type Init = SidebarInit;
    type Input = SidebarInput;
    type Output = SidebarOutput;
    type CommandOutput = ();

    view! {
        gtk::Box {
            set_orientation: gtk::Orientation::Vertical,

            #[name = "body_overlay"]
            gtk::Overlay {
                set_vexpand: true,

                // The account rail's strip (when it is on), then the
                // sidebar itself.
                #[wrap(Some)]
                set_child = &gtk::Box {
                    set_orientation: gtk::Orientation::Horizontal,

                    #[name = "rail_box"]
                    gtk::Box {
                        set_orientation: gtk::Orientation::Vertical,
                        set_visible: false,
                        add_css_class: "account-rail",
                    },

                    #[name = "rail_sep"]
                    gtk::Separator {
                        set_orientation: gtk::Orientation::Vertical,
                        set_visible: false,
                        add_css_class: "account-rail-sep",
                    },

                // The top block (compose bar, All Inboxes) is pinned above
                // the scroller so it never scrolls away; only the per-account
                // sections below scroll. Contacts/Attachments pin below it,
                // in the footer.
                #[name = "body_box"]
                gtk::Box {
                    set_orientation: gtk::Orientation::Vertical,
                    set_hexpand: true,

                    #[name = "pinned_box"]
                    gtk::Box {
                        set_orientation: gtk::Orientation::Vertical,
                    },

                    #[name = "sidebar_scroller"]
                    gtk::ScrolledWindow {
                        set_vexpand: true,
                        // External, not Never (see the message list's scroller): row
                        // content — a deeply indented folder tree, say — must not force
                        // the window's minimum width past what edge-tiling allows. The
                        // split view's min/max sidebar widths govern instead.
                        set_hscrollbar_policy: gtk::PolicyType::External,

                        #[name = "normal_box"]
                        gtk::Box {
                            set_orientation: gtk::Orientation::Vertical,
                        },
                    },

                    // Pinned footer, below the scroller: the Contacts and
                    // Attachments rows stay put against the sidebar's bottom
                    // edge no matter how tall the account list above grows.
                    // The update indicator stands beside it, at the
                    // sidebar's bottom right corner (see `update`).
                    gtk::Box {
                        set_orientation: gtk::Orientation::Horizontal,

                        #[name = "footer_box"]
                        gtk::Box {
                            set_orientation: gtk::Orientation::Vertical,
                            set_hexpand: true,
                        },

                        #[name = "update_button"]
                        gtk::Button {
                            set_visible: false,
                            set_valign: gtk::Align::End,
                            // Centred on the footer's last row (46px, in
                            // the list's 6px), at the sidebar's 12px edge.
                            set_margin_start: 6,
                            set_margin_end: 12,
                            set_margin_top: 6,
                            set_margin_bottom: 12,
                            set_icon_name: "arrows-circle-rotated-symbolic",
                            set_action_name: Some("win.updates"),
                            add_css_class: "circular",
                            add_css_class: "update-indicator",
                        },
                    },
                },
                },

                // Freeze-frame for rebuilds: the sidebar's last-rendered pixels,
                // shown over the swap so recreating every row never shimmers.
                // Anchored at the start and sized to the pixels it holds, so
                // the pane animating to or from the rail beneath it can never
                // stretch or squash the picture (the overlay clips it instead).
                #[name = "freeze_frame"]
                add_overlay = &gtk::Picture {
                    set_visible: false,
                    set_can_target: false,
                    set_halign: gtk::Align::Start,
                    set_content_fit: gtk::ContentFit::Fill,
                },
            },

        }
    }

    fn init(
        init: Self::Init,
        root: Self::Root,
        _sender: ComponentSender<Self>,
    ) -> ComponentParts<Self> {
        let color_provider = crate::ui::DisplayCss::new();

        let mut model = Sidebar {
            sections: Vec::new(),
            show_unified: false,
            unified_on: true,
            unified_chips: crate::config::UnifiedChips::default(),
            chevrons_left: false,
            account_click_folds: false,
            rail_dots: false,
            message_totals: false,
            trash_junk_unread: false,
            compose_button: true,
            refresh_bottom: false,
            rail_hold_lists: false,
            rail_lists_open: HashSet::new(),
            rail_custom_flip: HashSet::new(),
            rail_list_rows: Vec::new(),
            rail_list_badges: Vec::new(),
            rail_list_heading_badges: Vec::new(),
            header_watched: false,
            rail_fold: crate::config::RailFold::default(),
            revealers: HashMap::new(),
            chevrons: HashMap::new(),
            folder_lists: HashMap::new(),
            custom_folder_lists: HashMap::new(),
            custom_folders: HashMap::new(),
            tree_collapsed: HashMap::new(),
            tree_chevrons: HashMap::new(),
            tree_row_revealers: HashMap::new(),
            main_folders: HashMap::new(),
            main_row_revealers: HashMap::new(),
            freeze_frame: None,
            freeze_timer: std::rc::Rc::new(std::cell::RefCell::new(None)),
            freeze_fade: std::rc::Rc::new(std::cell::RefCell::new(None)),
            built_collapsed: init.collapsed,
            custom_revealers: HashMap::new(),
            custom_chevrons: HashMap::new(),
            unified_list: None,
            footer_list: None,
            contact_tree: None,
            tree_rows: std::rc::Rc::new(std::cell::RefCell::new(Vec::new())),
            attachments_row: None,
            calendar_row: None,
            contacts_row: None,
            sync_stack: None,
            sync_spinner: None,
            busy: false,
            offline: !crate::desktop::power::online(),
            sync_button: None,
            outbox_list: None,
            color_provider,
            selected: init.opening.filter(|_| !init.mirror).unwrap_or(Sel::None),
            collapsed: init.collapsed,
            quiet: std::rc::Rc::new(std::cell::Cell::new(false)),
            mirror: init.mirror,
            holds_modules: !init.mirror,
            start: if init.mirror { None } else { init.start },
            start_wait: false,
            reannounce: None,
            show_attachments: init.show_attachments,
            show_calendar: init.show_calendar,
            outbox_count: 0,
            unified_unread: 0,
            fresh: None,
            folder_badges: HashMap::new(),
            heading_badges: HashMap::new(),
            folder_totals: HashMap::new(),
            header_totals: Vec::new(),
            unified_badge: None,
            unified_expanded: init.unified_expanded,
            unified_revealer: None,
            unified_chevron: None,
            unified_inbox_list: None,
            unified_inboxes: Vec::new(),
            unified_inbox_badges: HashMap::new(),
            unified_folders: Vec::new(),
            unified_folders_expanded: init.filtered_expanded,
            favorite_folders: Vec::new(),
            favorites_expanded: init.favorites_expanded,
            smart_folders: Vec::new(),
            smart_expanded: init.smart_expanded,
            contacts_expanded: init.contacts_expanded,
            contacts_folded: init.contacts_folded.iter().cloned().collect(),
            contact_layout: Vec::new(),
            contact_chevrons: Vec::new(),
            smart_unread: HashMap::new(),
            smart_badges: HashMap::new(),
            filtered_rows: HashMap::new(),
            filtered_badges: HashMap::new(),
            account_circle_badges: HashMap::new(),
            tags: Vec::new(),
            tags_expanded: init.tags_expanded,
            tag_sections: HashMap::new(),
            favorite_sections: HashMap::new(),
            favorite_badges: HashMap::new(),
            favorites_folded: HashSet::new(),
            tag_unread: HashMap::new(),
            tag_badges: HashMap::new(),
            unified_kinds: crate::config::UnifiedKinds::NONE,
            kind_expanded: HashMap::from([
                (FolderKind::Starred, init.starred_expanded),
                (FolderKind::Sent, init.sent_expanded),
                (FolderKind::Drafts, init.drafts_expanded),
                (FolderKind::Archive, init.archive_expanded),
                (FolderKind::Junk, init.junk_expanded),
                (FolderKind::Trash, init.trash_expanded),
                (FolderKind::Snoozed, init.snoozed_expanded),
            ]),
            kind_widgets: HashMap::new(),
            rail_open: HashMap::new(),
            rail_open_accounts: HashMap::new(),
            rail_last_click: None,
            show_accounts: true,
            account_rail: false,
            glass: false,
            holo_shown: true,
            rail_asked: (false, false),
            rail_scope: RailScope::Unified,
            rail_pending: None,
            rail_last: HashMap::new(),
            contacts_view: false,
            contacts_drawn: (false, None),
            calendar_view: false,
            calendar_list: None,
            calendar_foot: None,
            attachments_view: false,
            attachments_panel: None,
            attachments_foot: None,
            module_search: Vec::new(),
            rail_list: None,
            rail_rows: Vec::new(),
            rail_badges: HashMap::new(),
            rail_unified_badge: None,
            rail_outbox_badge: None,
            filtered_placement: crate::config::SectionPlacement::AboveAccounts,
            tags_placement: crate::config::SectionPlacement::AboveAccounts,
            favorites_placement: crate::config::SectionPlacement::AboveAccounts,
            contacts_placement: crate::config::SectionPlacement::AboveAccounts,
            update: None,
        };

        let widgets = view_output!();
        picks::watch_user_input(&root);
        model.freeze_frame = Some(widgets.freeze_frame.clone());
        widgets
            .body_overlay
            .set_clip_overlay(&widgets.freeze_frame, true);
        // Never scroll-to-focus: a rebuild (folder drag-and-drop) destroys
        // the focused row, GTK hands focus to some early widget, and the
        // viewport would yank the sidebar to the top to show it — the
        // "jumps up then back down" on every drop. Sidebar scrolling is the
        // user's alone.
        if let Some(viewport) = widgets
            .sidebar_scroller
            .child()
            .and_downcast::<gtk::Viewport>()
        {
            viewport.set_scroll_to_focus(false);
        }

        ComponentParts { model, widgets }
    }

    fn update_with_view(
        &mut self,
        widgets: &mut Self::Widgets,
        msg: Self::Input,
        sender: ComponentSender<Self>,
        root: &Self::Root,
    ) {
        self.update_inner(widgets, msg, sender, root);
    }
}

impl Sidebar {
    fn update_inner(
        &mut self,
        widgets: &mut <Self as Component>::Widgets,
        msg: SidebarInput,
        sender: ComponentSender<Self>,
        _root: &<Self as Component>::Root,
    ) {
        // The app moving the view itself takes the account rail with it.
        let follow = matches!(
            msg,
            SidebarInput::MirrorSelection(_)
                | SidebarInput::SelectFolderRow { .. }
                | SidebarInput::SelectUnifiedRow
        );
        let after = sender.clone();
        let was = self.selected.clone();
        match msg {
            SidebarInput::ContactsFooterClicked => self.on_contacts_footer_clicked(sender),
            SidebarInput::AllContacts => self.on_contacts_row_clicked(sender),
            SidebarInput::RailPick(scope) => self.on_rail_pick(scope, widgets, sender),
            SidebarInput::ToggleRailList(scope) => self.on_toggle_rail_list(scope, widgets, &sender),
            SidebarInput::RailListPick(sel) => self.on_rail_list_pick(sel, widgets, &sender),
            SidebarInput::ToggleRailCustom(id) => self.on_toggle_rail_custom(id, widgets, &sender),
            SidebarInput::DropStart => self.on_drop_start(&sender),
            SidebarInput::Reannounce => self.on_reannounce(sender),
            SidebarInput::MirrorSelection(sel) => self.on_mirror_selection(sel),
            msg @ SidebarInput::SetContents { .. } => self.on_set_contents(msg, widgets, sender),
            SidebarInput::UnifiedRowSelected => self.on_unified_row_selected(sender),
            SidebarInput::SelectUnifiedRow => self.on_select_unified_row(sender),
            SidebarInput::AttachmentsRowSelected => self.on_attachments_row_selected(sender),
            SidebarInput::CalendarRowSelected => self.on_calendar_row_selected(sender),
            SidebarInput::ContactsRowClicked => self.on_contacts_row_clicked(sender),
            SidebarInput::SetContactTree(tree) => self.on_set_contact_tree(tree, sender),
            SidebarInput::ToggleContactsExpand => {
                self.toggle_row(UnifiedRow::Contacts, &sender);
            }
            SidebarInput::ToggleContactNode(key) => self.on_toggle_contact_node(key, sender),
            SidebarInput::ContactTreeSelected(scope) => {
                self.on_contact_tree_selected(scope, sender)
            }
            SidebarInput::ContactTreeDrop { keys, on, moving } => {
                let _ = sender.output(SidebarOutput::ContactDrop { keys, on, moving });
            }
            SidebarInput::ContactTreeMenu(action) => {
                let _ = sender.output(SidebarOutput::ContactTreeAction(action));
            }
            SidebarInput::OutboxRowSelected => self.on_outbox_row_selected(sender),
            SidebarInput::SetOutboxCount(count) => self.on_set_outbox_count(count, widgets, sender),
            SidebarInput::SetUpdate(label) => self.on_set_update(label, widgets, sender),
            SidebarInput::UnifiedInboxRowSelected(index) => {
                self.on_unified_inbox_row_selected(index, sender)
            }
            SidebarInput::ToggleUnifiedExpand => {
                self.toggle_row(UnifiedRow::Kind(FolderKind::Inbox), &sender)
            }
            SidebarInput::FilteredRowSelected { slot, index } => {
                self.on_filtered_row_selected(slot, index, sender)
            }
            SidebarInput::TagRowSelected { slot, index } => {
                self.on_tag_row_selected(slot, index, sender)
            }
            // The unified slot is a unified row; an account's is a heading.
            SidebarInput::ToggleTagsExpand(slot) => self.on_toggle_tags_expand(slot, sender),
            SidebarInput::ToggleAccountFavorites(id) => self.on_toggle_account_favorites(id),
            SidebarInput::ToggleFavoritesExpand => {
                self.toggle_row(UnifiedRow::Favorites, &sender);
            }
            SidebarInput::ToggleSmartExpand => self.on_toggle_smart_expand(sender),
            SidebarInput::SmartRowSelected(index) => self.on_smart_row_selected(index, sender),
            SidebarInput::SetSmartUnread(counts) => self.on_set_smart_unread(counts),
            SidebarInput::SetTagUnread(counts) => self.on_set_tag_unread(counts),
            SidebarInput::FavoriteRowSelected(index) => {
                self.on_favorite_row_selected(index, sender)
            }
            SidebarInput::ToggleFilteredExpand(slot) => {
                self.on_toggle_filtered_expand(slot, sender)
            }
            SidebarInput::UnifiedKindRowSelected(kind) => {
                self.on_unified_kind_row_selected(kind, sender)
            }
            SidebarInput::UnifiedFavoritesSelected => self.on_unified_favorites_selected(sender),
            SidebarInput::UnifiedFilteredSelected => self.on_unified_filtered_selected(sender),
            SidebarInput::UnifiedTagsSelected => self.on_unified_tags_selected(sender),
            SidebarInput::KindSubRowSelected { kind, index } => {
                self.on_kind_sub_row_selected(kind, index, sender)
            }
            SidebarInput::ToggleKindExpand(kind) => {
                self.toggle_row(UnifiedRow::Kind(kind), &sender)
            }
            SidebarInput::FolderRowSelected { account_id, index } => {
                self.on_folder_row_selected(account_id, index, sender)
            }
            SidebarInput::SelectFolderRow { account_id, path } => {
                self.on_select_folder_row(account_id, path, sender)
            }
            SidebarInput::SetUnread {
                folders,
                totals,
                unified,
                fresh,
            } => self.on_set_unread(folders, totals, unified, fresh),
            SidebarInput::SetAttachmentsRow(show) => {
                self.on_set_attachments_row(show, widgets, sender)
            }
            SidebarInput::SetCalendarRow(show) => self.on_set_calendar_row(show, widgets, sender),
            SidebarInput::SetGlass(on) => self.on_set_glass(on, widgets, &sender),
            SidebarInput::SetHoloShown(on) => {
                if std::mem::replace(&mut self.holo_shown, on) != on {
                    self.rebuild(widgets, &sender);
                }
            }
            SidebarInput::HoldModules(on) => self.on_hold_modules(on, widgets, &sender),
            SidebarInput::SetBusy(busy) => self.on_set_busy(busy),
            SidebarInput::SetOffline(offline) => self.on_set_offline(offline, widgets, &sender),
            SidebarInput::HeaderResized => self.place_strip(widgets, &sender),
            SidebarInput::SetCollapsed(collapsed) => {
                self.on_set_collapsed(collapsed, widgets, sender)
            }
            SidebarInput::ToggleCollapsed => self.on_toggle_collapsed(widgets, sender),
            SidebarInput::ToggleCollapseLocal(id) => self.on_toggle_collapse_local(id, sender),
            SidebarInput::RailAvatarClicked(id) => self.on_rail_avatar_clicked(id, sender),
            SidebarInput::ToggleCustomFoldersLocal(id) => {
                self.on_toggle_custom_folders_local(id, sender)
            }
            SidebarInput::ToggleFolderNode { account_id, path } => {
                self.toggle_folder_node(account_id, path, &sender);
            }
            SidebarInput::ReorderFolder {
                account_id,
                path,
                target,
                after,
            } => self.on_reorder_folder(account_id, path, target, after, sender),
            SidebarInput::ExpandForDrop(id) => self.on_expand_for_drop(id, sender),
            SidebarInput::DropOnFolder {
                account_id: dest_account,
                path: dest,
                payload,
            } => self.on_drop_on_folder(dest_account, dest, payload, sender),
        }
        // A click leaves the keyboard on the row it picked: hand it back to
        // the message list, so Ctrl+A and the single keys reach it (#797).
        if !follow && self.selected != was && self.selected.lists_mail() && picks::pointer_pick() {
            let _ = after.output(SidebarOutput::PointerPicked);
        }
        if self.selected != was {
            self.mark_rail_lists();
        }
        self.follow_contacts_view(&was, widgets, &after);
        self.follow_panel_views(&was, widgets, &after);
        if follow {
            self.follow_rail_scope(widgets, &after);
        }
    }
}

#[cfg(test)]
mod tests;
