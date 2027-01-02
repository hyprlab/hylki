//! The sidebar's right-click menus and the folder sort menu.

use super::*;
use crate::ui::context_menu::MenuAnchor;

/// The right-click menu of an account's Folders heading: how its folders
/// are sorted (its own choice, or Settings'), and Reset Folder Order when
/// it has one of its own.
pub(super) fn folder_sort_menu(
    section: &SectionData,
    sender: &ComponentSender<Sidebar>,
) -> Vec<Vec<MenuEntry>> {
    use crate::config::FolderSort;
    let id = section.account.id;
    let own = section.own_folder_sort;
    let pick = |label: String, sort: Option<FolderSort>| {
        let s = sender.clone();
        MenuEntry::new(label, move || {
            let _ = s.output(SidebarOutput::SetFolderSort {
                account_id: id,
                sort,
            });
        })
        .selected(own == sort)
    };
    let follow = i18n_f(
        "Follow Settings: {sort}",
        &[("sort", &section.default_folder_sort.label())],
    );
    let mut sections = vec![
        vec![pick(follow, None)],
        FolderSort::ALL
            .iter()
            .map(|&sort| pick(sort.label(), Some(sort)))
            .collect(),
    ];
    if !section.folder_order.is_empty() {
        let s = sender.clone();
        sections.push(vec![MenuEntry::new(
            i18n("Reset Folder Order"),
            move || {
                let _ = s.output(SidebarOutput::Context(CtxAction::ResetFolderOrder(id)));
            },
        )]);
    }
    sections
}

/// The context menu of one folder — the same wherever the folder is
/// listed (under its account, or as a filtered folder in the unified
/// section): `filtered` says a filter rule files into it, `nests` that
/// the account's folders can hold others.
pub(super) fn folder_menu_items(
    id: u32,
    f: &Folder,
    filtered: bool,
    has_filters: bool,
    favorite: bool,
    nests: bool,
) -> Vec<(&'static str, CtxAction)> {
    let mut items = vec![
        (
            i18n_noop("Mark as Read"),
            CtxAction::MarkFolderRead {
                account_id: id,
                folder_id: f.id,
            },
        ),
        (
            i18n_noop("Refresh"),
            CtxAction::RefreshFolder {
                account_id: id,
                folder_id: f.id,
            },
        ),
    ];
    // Favorites (#367): any folder can be kept at the top of the sidebar.
    items.push(if favorite {
        (
            i18n_noop("Remove from Favorites"),
            CtxAction::RemoveFavorite {
                account_id: id,
                path: f.path.clone(),
            },
        )
    } else {
        (
            i18n_noop("Add to Favorites"),
            CtxAction::AddFavorite {
                account_id: id,
                path: f.path.clone(),
            },
        )
    });
    // Rules normally only meet mail arriving in the Inbox; from here they
    // can be held up against whatever is already in this folder (#198).
    if has_filters && f.kind.takes_filters() {
        items.push((
            i18n_noop("Apply Filters"),
            CtxAction::ApplyFilters {
                account_id: id,
                folder_id: f.id,
            },
        ));
    }
    // A filter files into this folder: its rule is a click away.
    if filtered {
        items.push((
            i18n_noop("Edit Filter…"),
            CtxAction::EditFilter {
                account_id: id,
                path: f.path.clone(),
            },
        ));
    }
    // Mail past an age of the folder's own goes to Trash (#842).
    if crate::app::takes_an_age(f.kind) {
        items.push((
            i18n_noop("Delete Old Messages…"),
            CtxAction::DeleteOldMail {
                account_id: id,
                path: f.path.clone(),
            },
        ));
    }
    // Only user-created folders can be renamed or deleted, or hold
    // folders of their own (as a drag onto one allows, #554), where the
    // server lets them.
    if f.kind == FolderKind::Custom {
        if nests && !f.childless {
            items.push((
                i18n_noop("New Folder…"),
                CtxAction::NewFolder {
                    account_id: id,
                    parent: f.path.clone(),
                },
            ));
        }
        items.push((
            i18n_noop("Rename Folder…"),
            CtxAction::RenameFolder {
                account_id: id,
                name: f.name.clone(),
                path: f.path.clone(),
            },
        ));
        items.push((
            i18n_noop("Delete Folder…"),
            CtxAction::DeleteFolder {
                account_id: id,
                name: f.name.clone(),
                path: f.path.clone(),
            },
        ));
        // And hidden (#239): only a plain folder, since a role folder out
        // of sight would still be where mail is filed to.
        items.push((
            i18n_noop("Hide Folder"),
            CtxAction::HideFolder {
                account_id: id,
                path: f.path.clone(),
            },
        ));
    }
    // Trash and Junk can be emptied outright (#152).
    let empty_label = match f.kind {
        FolderKind::Trash => Some(i18n_noop("Empty Trash…")),
        FolderKind::Junk => Some(i18n_noop("Empty Junk…")),
        _ => None,
    };
    if let Some(label) = empty_label {
        items.push((
            label,
            CtxAction::EmptyFolder {
                account_id: id,
                folder_id: f.id,
                name: f.name.clone(),
                path: f.path.clone(),
            },
        ));
    }
    items
}

/// Right-click on a tag row, wherever tags are listed: edit it in Settings.
pub(super) fn attach_tag_context_menu(
    list: &gtk::ListBox,
    keywords: Vec<String>,
    sender: &ComponentSender<Sidebar>,
) {
    let click = gtk::GestureClick::new();
    click.set_button(gtk::gdk::BUTTON_SECONDARY);
    let cs = sender.clone();
    let list_w = list.clone();
    click.connect_pressed(move |_, _, x, y| {
        if let Some(k) = list_w
            .row_at_y(y as i32)
            .and_then(|row| keywords.get(row.index() as usize))
        {
            show_sidebar_menu(
                &list_w,
                x,
                y,
                vec![(i18n_noop("Edit Tag…"), CtxAction::EditTag(k.clone()))],
                &cs,
            );
        }
    });
    crate::ui::context_menu::hold_for_menu(list, &click);
    list.add_controller(click);
}

/// Wire a right-click menu (Mark as Read / Refresh / Delete) onto a folder list;
/// `folders` maps the list's row indices to their folders.
#[allow(clippy::too_many_arguments)]
pub(super) fn attach_folder_context_menu(
    list: &gtk::ListBox,
    id: u32,
    folders: Vec<Folder>,
    filtered: Vec<String>,
    containers: Vec<String>,
    favorites: Vec<String>,
    has_filters: bool,
    nests: bool,
    sender: &ComponentSender<Sidebar>,
) {
    let click = gtk::GestureClick::new();
    click.set_button(gtk::gdk::BUTTON_SECONDARY);
    let cs = sender.clone();
    let list_w = list.clone();
    click.connect_pressed(move |_, _, x, y| {
        if let Some(f) = list_w
            .row_at_y(y as i32)
            .and_then(|row| folders.get(row.index() as usize))
        {
            // A container (`tree::container_ancestors`) is no folder the
            // server will act on: every entry here would be refused.
            // Nor is the flagged-mail Starred row (`add_flag_starred`).
            if containers.contains(&f.path) || f.path.is_empty() {
                return;
            }
            let items = folder_menu_items(
                id,
                f,
                filtered.contains(&f.path),
                has_filters,
                favorites.contains(&f.path),
                nests,
            );
            show_sidebar_menu(&list_w, x, y, items, &cs);
        }
    });
    crate::ui::context_menu::hold_for_menu(list, &click);
    list.add_controller(click);
}

/// Right-click an account, its header or its circle in the account rail:
/// act on the account or its inbox. `hold` adds a long press for touch.
/// `beside` opens the menu to the right of the circle, pointing at it, in
/// place of at the click.
pub(super) fn attach_account_menu(
    header: &impl IsA<gtk::Widget>,
    section: &SectionData,
    hold: bool,
    beside: bool,
    sender: &ComponentSender<Sidebar>,
) {
    let id = section.account.id;
    let inbox_id = section
        .folders
        .iter()
        .find(|f| f.kind == FolderKind::Inbox)
        .map(|f| f.id);
    let own_order = !section.folder_order.is_empty();
    let top_level = section.hierarchy.top_level;
    let trouble = trouble::Trouble::of(section);
    let click = gtk::GestureClick::new();
    click.set_button(gtk::gdk::BUTTON_SECONDARY);
    let cs = sender.clone();
    let header_w = header.clone().upcast::<gtk::Widget>();
    click.connect_pressed(move |_, _, x, y| {
        let mut sections = Vec::new();
        if let Some(t) = trouble.clone() {
            let at = trouble::pointing(&header_w, beside);
            sections.push(t.menu_items(&header_w, at, &cs));
        }
        let mut items: Vec<(&str, CtxAction)> = Vec::new();
        if let Some(fid) = inbox_id {
            items.push((
                i18n_noop("Mark Inbox as Read"),
                CtxAction::MarkFolderRead {
                    account_id: id,
                    folder_id: fid,
                },
            ));
            items.push((
                i18n_noop("Refresh"),
                CtxAction::RefreshFolder {
                    account_id: id,
                    folder_id: fid,
                },
            ));
        }
        if top_level {
            items.push((
                i18n_noop("New Folder…"),
                CtxAction::NewFolder {
                    account_id: id,
                    parent: String::new(),
                },
            ));
        }
        if own_order {
            items.push((
                i18n_noop("Reset Folder Order"),
                CtxAction::ResetFolderOrder(id),
            ));
        }
        items.push((
            i18n_noop("Account Settings…"),
            CtxAction::OpenAccountSettings(id),
        ));
        items.push((i18n_noop("Remove Account…"), CtxAction::RemoveAccount(id)));
        let anchor = beside
            .then(|| super::account_rail::item_rect(&header_w))
            .flatten()
            .map_or(MenuAnchor::Point(x, y), MenuAnchor::Beside);
        sections.push(items.into_iter().map(|(l, a)| (l, a.into())).collect());
        show_sidebar_menu_at(&header_w, anchor, sections, &cs);
    });
    if hold {
        crate::ui::context_menu::hold_for_menu(header, &click);
    }
    header.add_controller(click);
}

/// Pop up a right-click context menu of `items` anchored at (x, y) in
/// `parent`, styled to GNOME HIG (sized to content, no scrollbar).
pub(super) fn show_sidebar_menu(
    parent: &impl IsA<gtk::Widget>,
    x: f64,
    y: f64,
    items: Vec<(&str, CtxAction)>,
    sender: &ComponentSender<Sidebar>,
) {
    let items = items.into_iter().map(|(l, a)| (l, a.into())).collect();
    show_sidebar_menu_at(parent, MenuAnchor::Point(x, y), vec![items], sender);
}

/// What an entry of a sidebar menu does.
#[derive(Clone)]
pub(super) enum Pick {
    /// Something the app does.
    App(CtxAction),
    /// Something the sidebar shows itself.
    Here(std::rc::Rc<dyn Fn()>),
}

impl Pick {
    pub(super) fn here(f: impl Fn() + 'static) -> Self {
        Pick::Here(std::rc::Rc::new(f))
    }
}

impl From<CtxAction> for Pick {
    fn from(action: CtxAction) -> Self {
        Pick::App(action)
    }
}

/// [`show_sidebar_menu`] at either kind of anchor: an item in the account
/// rail has its menu open to its right, pointing at it.
pub(super) fn show_sidebar_menu_at(
    parent: &impl IsA<gtk::Widget>,
    anchor: MenuAnchor,
    sections: Vec<Vec<(&str, Pick)>>,
    sender: &ComponentSender<Sidebar>,
) {
    // The pick goes out once the menu has closed: an action that rebuilds
    // the sidebar would otherwise take the menu's parent list away while
    // the menu is still closing, and GTK, handing focus back to it, gives
    // it to the first list instead (see `rebuild_normal`).
    let chosen: std::rc::Rc<std::cell::RefCell<Option<Pick>>> = Default::default();
    let entry = |(label, pick): (&str, Pick)| {
        let chosen = chosen.clone();
        MenuEntry::new(i18n(label), move || {
            *chosen.borrow_mut() = Some(pick.clone());
        })
    };
    let entries = sections
        .into_iter()
        .map(|items| items.into_iter().map(entry).collect())
        .collect();
    let popover =
        crate::ui::context_menu::show_context_menu_anchored(parent, anchor, None, entries);
    let s = sender.clone();
    popover.connect_closed(move || {
        if let Some(pick) = chosen.borrow_mut().take() {
            let s = s.clone();
            gtk::glib::idle_add_local_once(move || match pick {
                Pick::App(action) => {
                    let _ = s.output(SidebarOutput::Context(action));
                }
                Pick::Here(show) => show(),
            });
        }
    });
}
