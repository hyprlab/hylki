//! The keyboard help: the command palette's key, menu entries that show their
//! keys, and the shortcut tables the shortcuts window lists.

use adw::prelude::*;
use relm4::prelude::*;

use crate::config::ReadingPane;
use crate::i18n::{i18n, i18n_noop};
use crate::models::FolderKind;
use crate::ui::preferences::PrefOutput;
use crate::ui::keymap::{
    action_named, held_key, held_shortcut, help_rows, Command, Group, Scheme, Shortcut,
};
use crate::ui::sidebar::CtxAction;

use super::filter_run::FilterScope;
use super::palette_actions::{contacts_key, key_of, view_key};
use super::palette_here::merged;
use super::read_history::HistoryStep;
use super::types::UnifiedView;
use super::{AppModel, AppMsg};

/// Ctrl+K opens the command palette (#399) wherever the keyboard is, a
/// composer included: in the capture phase, ahead of a focused editor that
/// keeps the other Ctrl keys for its text. Ctrl+Shift+K opens it with `>`
/// typed, on the actions only.
pub(super) fn palette_key(sender: &ComponentSender<AppModel>) -> gtk::EventControllerKey {
    let keys = gtk::EventControllerKey::new();
    keys.set_propagation_phase(gtk::PropagationPhase::Capture);
    let s = sender.input_sender().clone();
    keys.connect_key_pressed(move |keys, keyval, _, state| {
        if let Some((_, Shortcut::Run(Command::Palette(actions)))) = held_shortcut(keyval, state) {
            // Not over a dialog already up, the palette itself among them.
            let dialog = keys.widget().is_some_and(|w| {
                w.downcast_ref::<adw::ApplicationWindow>()
                    .map(|w| w.visible_dialog().is_some())
                    .or_else(|| {
                        w.downcast_ref::<adw::Window>()
                            .map(|w| w.visible_dialog().is_some())
                    })
                    .unwrap_or(false)
            });
            if dialog {
                return gtk::glib::Propagation::Proceed;
            }
            let _ = s.send(AppMsg::CommandPalette(actions));
            return gtk::glib::Propagation::Stop;
        }
        gtk::glib::Propagation::Proceed
    });
    keys
}

/// A menu entry that shows the keys of its action even though they belong
/// to another (see `accounts-key`) or are read by a phone's sheet.
pub(super) fn keyed_item(label: &str, action: &str) -> gtk::gio::MenuItem {
    let item = gtk::gio::MenuItem::new(Some(label), Some(action));
    show_key(&item, action);
    item
}

fn show_key(item: &gtk::gio::MenuItem, action: &str) {
    let key = action_named(action)
        .and_then(held_key)
        .map(|k| k.accel().to_variant());
    item.set_attribute_value("accel", key.as_ref());
}

/// Give the entries `keyed_item` made in `menu` the keys as they are now.
/// An item in a menu is fixed, so each is replaced.
pub(super) fn rekey_menu(menu: &gtk::gio::Menu) {
    for i in 0..menu.n_items() {
        for link in ["section", "submenu"] {
            if let Some(inner) = menu.item_link(i, link).and_downcast::<gtk::gio::Menu>() {
                rekey_menu(&inner);
            }
        }
        let action = menu
            .item_attribute_value(i, "action", Some(gtk::glib::VariantTy::STRING))
            .and_then(|v| v.get::<String>());
        let Some(action) = action.filter(|a| KEYED_ITEMS.contains(&a.as_str())) else {
            continue;
        };
        let item = gtk::gio::MenuItem::from_model(menu, i);
        show_key(&item, &action);
        menu.remove(i);
        menu.insert_item(i, &item);
    }
}

/// The actions of the entries made with [`keyed_item`].
const KEYED_ITEMS: [&str; 7] = [
    "app.classic-layout",
    "app.show-accounts",
    "app.compose-button",
    "app.day-panel",
    "app.task-panel",
    "app.toggle-sidebar",
    "win.console",
];

/// The rows of the reference window that no setting changes, by section:
/// the others come first, from the keymap's table (#803).
const FIXED_HELP: [(Group, &[(&str, &str)]); 4] = [
    (
        Group::Move,
        &[(
            "→  /  ←",
            i18n_noop("Open or fold a conversation in the list"),
        )],
    ),
    (
        Group::Act,
        &[
            (
                "1 … 9",
                i18n_noop("Add or remove a tag (the first nine, in Settings order)"),
            ),
            ("0", i18n_noop("Remove every tag")),
        ],
    ),
    (
        Group::Write,
        &[
            ("Ctrl+Enter", i18n_noop("Send the message you are writing")),
            ("Ctrl+Shift+A", i18n_noop("Attach files")),
            (
                "Ctrl+Shift+T  /  C  /  B",
                i18n_noop("Go to To, Cc or Bcc, showing the row"),
            ),
            (
                "Esc",
                i18n_noop("Back out of a reply and return to the list"),
            ),
            (
                "Ctrl+.  or  Ctrl+;",
                i18n_noop("Insert an emoji at the cursor"),
            ),
            (
                "Shift+Return",
                i18n_noop("New paragraph (Return starts a new line, unless Settings swaps them)"),
            ),
            (
                "Ctrl+B  /  Ctrl+I  /  Ctrl+U",
                i18n_noop("Bold, italic, underline"),
            ),
        ],
    ),
    (
        Group::Other,
        &[
            (
                "Ctrl+Z",
                i18n_noop("Undo the last action, or the last edit while you are writing"),
            ),
            ("Ctrl+Shift+Z", i18n_noop("Redo it (Ctrl+Y does the same while you are writing)")),
            (
                "Ctrl+F",
                i18n_noop("Search the Settings window, when it is open"),
            ),
            (
                "Ctrl+W",
                i18n_noop("Close the window (background sync keeps running)"),
            ),
            ("Ctrl+Q", i18n_noop("Quit Hylki entirely")),
        ],
    ),
];

/// The attachment keys, a section of their own after Writing.
const ATTACHMENT_HELP: &[(&str, &str)] = &[
    ("Space", i18n_noop("Preview the highlighted attachment")),
    ("Enter", i18n_noop("Open the highlighted attachment")),
    (
        "←  /  →",
        i18n_noop("Previous or next in the gallery’s preview"),
    ),
    ("Esc", i18n_noop("Close the gallery’s preview")),
];

/// Gmail's two-key sequences (#392), which no setting changes either.
const GMAIL_SEQUENCES: [(Group, &[(&str, &str)]); 2] = [
    (
        Group::Move,
        &[
            ("g  i", i18n_noop("Go to Inbox")),
            ("g  s", i18n_noop("Go to Starred")),
            ("g  t", i18n_noop("Go to Sent")),
            ("g  d", i18n_noop("Go to Drafts")),
            ("g  a", i18n_noop("Go to Archive")),
            ("g  c", i18n_noop("Go to Contacts")),
            ("g  h", i18n_noop("Recently Read")),
        ],
    ),
    (
        Group::Act,
        &[
            ("*  a  /  *  n", i18n_noop("Select every row, or none")),
            ("*  r  /  *  u", i18n_noop("Select the read or the unread conversations")),
            ("*  s  /  *  t", i18n_noop("Select the starred or the unstarred conversations")),
        ],
    ),
];

/// The reference window's sections under `scheme`, translated: the keys
/// Settings can change as they are now, then those that stay.
fn help_sections(scheme: Scheme) -> Vec<(String, Vec<(String, String)>)> {
    let fixed = |table: &[(Group, &[(&str, &str)])], group: Group| -> Vec<(String, String)> {
        table
            .iter()
            .filter(|(g, _)| *g == group)
            .flat_map(|(_, rows)| rows.iter())
            .map(|(keys, what)| ((*keys).to_string(), i18n(what)))
            .collect()
    };
    let mut out = Vec::new();
    for group in Group::ALL {
        let mut rows = help_rows(scheme, group);
        if scheme == Scheme::Gmail {
            rows.extend(fixed(&GMAIL_SEQUENCES, group));
        }
        rows.extend(fixed(&FIXED_HELP, group));
        out.push((i18n(group.title()), rows));
        if group == Group::Write {
            let rows = ATTACHMENT_HELP
                .iter()
                .map(|(keys, what)| ((*keys).to_string(), i18n(what)))
                .collect();
            out.push((i18n("Attachments"), rows));
        }
    }
    out
}

impl AppModel {
    /// What the command palette offers now (#399): what the composer or the
    /// calendar in use has keys for, the actions that apply to what is open
    /// or selected, then the views, every account's folders and the tags.
    pub(super) fn command_palette_entries(
        &self,
        sender: &ComponentSender<Self>,
    ) -> Vec<crate::ui::command_palette::Entry> {
        use crate::ui::command_palette::Entry;
        let here = self.here_entries();
        let mut out = Vec::new();
        let action = i18n("Action");
        let mut add = |title: String, detail: &str, key: &str, msg: fn() -> AppMsg| {
            let s = sender.input_sender().clone();
            out.push(Entry {
                title,
                detail: detail.to_string(),
                key: key.to_string(),
                action: true,
                run: Box::new(move || {
                    let _ = s.send(msg());
                }),
            });
        };
        add(i18n("New Message"), &action, &key_of(Shortcut::Compose), || AppMsg::Compose);
        add(
            i18n("New Message from Template"),
            &action,
            &key_of(Shortcut::Run(Command::NewFromTemplate)),
            || AppMsg::NewFromTemplate,
        );
        if self.reply_target().is_some() {
            add(i18n("Reply"), &action, &key_of(Shortcut::Reply), || AppMsg::Reply);
            add(i18n("Reply to All"), &action, &key_of(Shortcut::ReplyAll), || {
                AppMsg::ReplyAll
            });
            add(i18n("Forward"), &action, &key_of(Shortcut::Forward), || AppMsg::Forward);
            add(i18n("Edit as New Message"), &action, "", || {
                AppMsg::EditAsNewCurrent
            });
            add(i18n("View Source"), &action, &key_of(Shortcut::Run(Command::ViewSource)), || {
                AppMsg::ViewSource
            });
            add(i18n("Save as File…"), &action, "", || {
                AppMsg::SaveAsFileCurrent
            });
            add(i18n("Print Message…"), &action, &key_of(Shortcut::Run(Command::Print)), || AppMsg::PrintMessage);
            add(i18n("Print Preview"), &action, &key_of(Shortcut::Run(Command::PrintPreview)), || {
                AppMsg::PrintPreview
            });
            add(i18n("Find in Message"), &action, "", || {
                AppMsg::OpenReaderFind
            });
        }
        if self.acts_on_selection() {
            add(i18n("Archive"), &action, &key_of(Shortcut::Archive), || AppMsg::Archive);
            if self.snooze_offered() {
                add(i18n("Snooze"), &action, &key_of(Shortcut::Snooze), || AppMsg::SnoozeMenu);
            }
            add(i18n("Delete"), &action, "Delete", || AppMsg::Delete);
            add(i18n("Delete Permanently"), &action, "Shift+Delete", || {
                AppMsg::DeleteForever
            });
            add(i18n("Mark as Spam"), &action, &key_of(Shortcut::Spam), || AppMsg::MarkSpam);
            add(i18n("Star or Remove Star"), &action, &key_of(Shortcut::Star), || {
                AppMsg::ToggleStar
            });
            add(i18n("Mark as Read or Unread"), &action, &key_of(Shortcut::ToggleRead), || {
                AppMsg::ToggleReadCurrent
            });
            add(i18n("Move to Folder"), &action, &key_of(Shortcut::MoveTo), || AppMsg::MoveToMenu);
            add(i18n("Tags"), &action, &key_of(Shortcut::Label), || AppMsg::ReaderTagMenu);
        }
        if !self.filters.is_empty() {
            add(i18n("Apply Filters"), &action, &key_of(Shortcut::Run(Command::ApplyFilters)), || {
                AppMsg::ApplyFilters(FilterScope::OnShow)
            });
        }
        // The messages read before (#824).
        if self.read_history.can_go_back() {
            add(i18n("Go Back"), &action, &key_of(Shortcut::Run(Command::GoBack)), || {
                AppMsg::History(HistoryStep::Back)
            });
        }
        if self.read_history.can_go_forward() {
            add(i18n("Go Forward"), &action, &key_of(Shortcut::Run(Command::GoForward)), || {
                AppMsg::History(HistoryStep::Forward)
            });
        }
        add(i18n("Recently Read"), &action, &key_of(Shortcut::RecentlyRead), || {
            AppMsg::History(HistoryStep::Menu)
        });
        add(i18n("Open Message File…"), &action, &key_of(Shortcut::Run(Command::OpenFile)), || {
            AppMsg::PickMessageFile
        });
        add(i18n("Import Mail…"), &action, "", || AppMsg::ImportMail);
        add(i18n("Undo"), &action, "Ctrl+Z", || AppMsg::Undo);
        add(i18n("Redo"), &action, "Ctrl+Shift+Z", || AppMsg::Redo);
        add(i18n("Check for New Mail"), &action, &key_of(Shortcut::Refresh), || {
            AppMsg::Refresh
        });
        // In a composer or the calendar that searches there, which they list.
        if here.is_empty() {
            add(i18n("Search Messages"), &action, &key_of(Shortcut::Search), || {
                AppMsg::OpenListSearch
            });
        }
        add(i18n("Expand or Collapse the Sidebar"), &action, &key_of(Shortcut::Run(Command::Sidebar)), || {
            AppMsg::ToggleSidebar
        });
        add(i18n("Show Reading Pane on the Right"), &action, &key_of(Shortcut::Run(Command::Pane(ReadingPane::Right))), || {
            AppMsg::SetReadingPane(ReadingPane::Right)
        });
        add(i18n("Show Reading Pane Below the List"), &action, &key_of(Shortcut::Run(Command::Pane(ReadingPane::Below))), || {
            AppMsg::SetReadingPane(ReadingPane::Below)
        });
        add(i18n("Hide Reading Pane"), &action, &key_of(Shortcut::Run(Command::Pane(ReadingPane::Off))), || {
            AppMsg::SetReadingPane(ReadingPane::Off)
        });
        let grouping = if self.threading {
            i18n("Turn Conversation Grouping Off")
        } else {
            i18n("Turn Conversation Grouping On")
        };
        add(grouping, &action, &key_of(Shortcut::Run(Command::Grouping)), || AppMsg::ToggleThreading);
        add(i18n("Settings"), &action, &key_of(Shortcut::Run(Command::Settings)), || AppMsg::OpenSettings);
        add(i18n("Mail Accounts"), &action, "", || AppMsg::OpenAccounts);
        add(i18n("New Smart Folder…"), &action, "", || {
            AppMsg::SidebarContext(CtxAction::NewSmartFolder)
        });
        add(i18n("Keyboard Shortcuts"), &action, "Ctrl+?", || {
            AppMsg::ShowShortcuts
        });
        add(i18n("About Hylki"), &action, "", || AppMsg::OpenAbout);
        {
            let mut focus = self.focus;
            focus.enabled = !focus.enabled;
            let s = sender.input_sender().clone();
            out.push(Entry {
                title: if focus.enabled {
                    i18n("Turn Focus Mode On")
                } else {
                    i18n("Turn Focus Mode Off")
                },
                detail: action.clone(),
                key: key_of(Shortcut::Run(Command::FocusMode)),
                action: true,
                run: Box::new(move || {
                    let _ = s.send(AppMsg::Pref(PrefOutput::SetFocusMode(focus)));
                }),
            });
        }

        out.extend(self.more_palette_entries(sender));

        let view = i18n("View");
        let mut go = |title: String, detail: String, key: &str, msg: Box<dyn Fn() -> AppMsg>| {
            let s = sender.input_sender().clone();
            out.push(Entry {
                title,
                detail,
                key: key.to_string(),
                action: false,
                run: Box::new(move || {
                    let _ = s.send(msg());
                }),
            });
        };
        // The merged views the sidebar lists, under the sidebar's names.
        let every = i18n("All accounts");
        for kind in [
            FolderKind::Inbox,
            FolderKind::Starred,
            FolderKind::Sent,
            FolderKind::Drafts,
            FolderKind::Archive,
            FolderKind::Junk,
            FolderKind::Trash,
            FolderKind::Snoozed,
        ] {
            let listed = if kind == FolderKind::Inbox {
                self.unified_inboxes_shown()
            } else {
                self.unified_kinds_listed().has(kind)
            };
            if listed {
                go(
                    crate::ui::sidebar::kind_label(kind),
                    every.clone(),
                    view_key(kind),
                    Box::new(move || AppMsg::UnifiedSelected(UnifiedView::Kind(kind))),
                );
            }
        }
        go(
            i18n("Contacts"),
            view.clone(),
            contacts_key(),
            Box::new(|| AppMsg::OpenContacts),
        );
        if self.show_calendar {
            go(
                i18n("Calendars"),
                view.clone(),
                "",
                Box::new(|| AppMsg::ShowCalendar),
            );
            go(
                i18n("Day Panel"),
                view.clone(),
                &key_of(Shortcut::Run(Command::DayPanel)),
                Box::new(|| AppMsg::ToggleDayPanel),
            );
            go(
                i18n("Task Panel"),
                view.clone(),
                &key_of(Shortcut::Run(Command::TaskPanel)),
                Box::new(|| AppMsg::ToggleTaskPanel),
            );
        }
        go(
            i18n("Attachments"),
            view.clone(),
            "",
            Box::new(|| AppMsg::ShowAttachments),
        );
        go(
            i18n("Outbox"),
            view.clone(),
            "",
            Box::new(|| AppMsg::ShowOutbox),
        );
        for email in self.ordered_emails() {
            let Some(account) = self.accounts.iter().find(|a| a.email == email) else {
                continue;
            };
            for f in self.folders.get(&account.id).into_iter().flatten() {
                let (account_id, folder_id, name, path) =
                    (account.id, f.id, f.name.clone(), f.path.clone());
                go(
                    f.name.clone(),
                    format!("{} · {}", account.label, f.path),
                    "",
                    Box::new(move || AppMsg::FolderSelected {
                        account_id,
                        folder_id,
                        name: name.clone(),
                        path: path.clone(),
                    }),
                );
            }
        }
        let tag = i18n("Tag");
        for t in &self.tags {
            let keyword = t.keyword.clone();
            go(
                t.name.clone(),
                tag.clone(),
                "",
                Box::new(move || AppMsg::TagSelected {
                    keyword: Some(keyword.clone()),
                    account: None,
                }),
            );
        }
        let smart = i18n("Smart Folder");
        for f in &self.smart_folders {
            let id = f.id.clone();
            go(
                f.name.clone(),
                smart.clone(),
                "",
                Box::new(move || AppMsg::SmartSelected(id.clone())),
            );
        }
        merged(here, out)
    }

    /// A plain window listing every keyboard shortcut.
    pub(super) fn build_shortcuts_window(&self) -> adw::Window {
        // Wide enough that the longest keys ("Ctrl+B  /  Ctrl+I  /  Ctrl+U")
        // leave the description room for a line or two (#392).
        let win = adw::Window::builder()
            .transient_for(&self.window)
            .modal(true)
            .title(i18n("Keyboard Shortcuts"))
            .default_width(600)
            .default_height(640)
            .build();

        let page = gtk::Box::new(gtk::Orientation::Vertical, 0);
        page.set_margin_top(12);
        page.set_margin_bottom(18);
        page.set_margin_start(18);
        page.set_margin_end(18);

        if !self.single_key.get() {
            let text = if self.gmail_keys.get() {
                i18n("Single-key shortcuts are switched off, and Gmail keys with them. Turn them on in Settings → System.")
            } else {
                i18n("Single-key shortcuts are switched off. Turn them on in Settings → System.")
            };
            let off = gtk::Label::new(Some(text.as_str()));
            off.add_css_class("dim-label");
            off.set_wrap(true);
            off.set_xalign(0.0);
            off.set_margin_bottom(12);
            page.append(&off);
        }

        let scheme = if self.gmail_keys.get() {
            Scheme::Gmail
        } else {
            Scheme::Hylki
        };
        let alternative = i18n(" or ");
        for (section, keys) in help_sections(scheme) {
            let title = gtk::Label::new(Some(section.as_str()));
            title.add_css_class("heading");
            title.set_halign(gtk::Align::Start);
            title.set_margin_top(14);
            title.set_margin_bottom(6);
            page.append(&title);

            let list = gtk::ListBox::new();
            list.add_css_class("boxed-list");
            list.set_selection_mode(gtk::SelectionMode::None);
            for (key, what) in keys {
                let row = adw::ActionRow::builder().title(what).build();
                let key = key.replace(" or ", &alternative);
                let label = gtk::Label::new(Some(key.as_str()));
                label.add_css_class("shortcut-key");
                label.set_valign(gtk::Align::Center);
                row.add_suffix(&label);
                list.append(&row);
            }
            page.append(&list);
        }

        // Which number is which tag (#157): the first nine, in Settings
        // order, each with its swatch. Only when there are tags to list.
        if !self.tags.is_empty() {
            let title = gtk::Label::new(Some(i18n("Your tags").as_str()));
            title.add_css_class("heading");
            title.set_halign(gtk::Align::Start);
            title.set_margin_top(14);
            title.set_margin_bottom(6);
            page.append(&title);
            let list = gtk::ListBox::new();
            list.add_css_class("boxed-list");
            list.set_selection_mode(gtk::SelectionMode::None);
            for (i, tag) in self.tags.iter().take(9).enumerate() {
                let row = adw::ActionRow::builder()
                    .title(gtk::glib::markup_escape_text(&tag.name))
                    .build();
                row.add_prefix(&crate::ui::context_menu::swatch_widget(&tag.color, true));
                let label = gtk::Label::new(Some(&(i + 1).to_string()));
                label.add_css_class("shortcut-key");
                label.set_valign(gtk::Align::Center);
                row.add_suffix(&label);
                list.append(&row);
            }
            page.append(&list);
        }

        let scroller = gtk::ScrolledWindow::builder()
            .hscrollbar_policy(gtk::PolicyType::Never)
            .vexpand(true)
            .child(&page)
            .build();
        let tv = adw::ToolbarView::new();
        // Settings' editor for the single keys (#803), from the list of
        // them.
        let header = adw::HeaderBar::new();
        let customize = gtk::Button::with_label(&i18n("Customize…"));
        customize.set_tooltip_text(Some(&i18n("Customize Shortcuts")));
        {
            let win = win.clone();
            let s = self.self_sender.clone();
            customize.connect_clicked(move |_| {
                win.close();
                s.emit(AppMsg::CustomizeShortcuts);
            });
        }
        header.pack_start(&customize);
        tv.add_top_bar(&header);
        tv.set_content(Some(&scroller));
        win.set_content(Some(&tv));

        // Escape closes it, as does the accelerator that opened it. A reference
        // you can't dismiss with the key you opened it with is a nuisance.
        let keys = gtk::EventControllerKey::new();
        let closer = win.clone();
        keys.connect_key_pressed(move |_, keyval, _, state| {
            let ctrl = state.contains(gtk::gdk::ModifierType::CONTROL_MASK);
            let toggles = ctrl && matches!(keyval, gtk::gdk::Key::question | gtk::gdk::Key::slash);
            if keyval == gtk::gdk::Key::Escape || toggles || keyval == gtk::gdk::Key::F1 {
                closer.close();
                return gtk::glib::Propagation::Stop;
            }
            gtk::glib::Propagation::Proceed
        });
        win.add_controller(keys);

        win.present();
        win
    }

    /// (Re)build the burger menu's help section: the Console entry appears
    /// only while Console mode is enabled in Settings.
    pub(super) fn rebuild_help_menu(&self) {
        self.help_menu.remove_all();
        let status_bar = if self.status_bar_shown {
            i18n("Hide Status Bar")
        } else {
            i18n("Show Status Bar")
        };
        self.help_menu
            .append(Some(status_bar.as_str()), Some("win.status-bar"));
        if self.console_mode {
            self.help_menu.append_item(&keyed_item(
                &i18n("Console"),
                "win.console",
            ));
        }
        self.help_menu.append(
            Some(i18n("Keyboard Shortcuts").as_str()),
            Some("win.shortcuts"),
        );
        if let Some(label) = self.update_menu_label() {
            self.help_menu.append(Some(label.as_str()), Some("win.updates"));
        }
        self.help_menu.append(
            Some(format!("{} {}", i18n("About"), crate::APP_NAME).as_str()),
            Some("win.about"),
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_shortcut_is_documented() {
        // The reference window is the only place in the app the keys are
        // written down, so a shortcut without a line there would be
        // invisible.
        let documented: Vec<String> = help_sections(Scheme::Hylki)
            .into_iter()
            .flat_map(|(_, rows)| rows.into_iter().map(|(key, _)| key))
            .collect();
        for key in [
            "j  or  ↓",
            "r  or  Ctrl+R",
            "Shift+R  or  Ctrl+Shift+R",
            "c  or  Ctrl+N",
            "Ctrl+U",
            "Ctrl+Shift+T",
            "a",
            "d  or  Delete",
            "w",
            "b",
            "x",
            "?  or  Ctrl+?  or  F1",
            "1 … 9",
            "0",
            "/  or  Ctrl+F",
            "Ctrl+.  or  Ctrl+;",
            "F5",
            "Alt+←",
            "Alt+→",
            "Ctrl+Tab",
            "Ctrl+H",
            "Ctrl+K",
            "Ctrl+Shift+F",
            "Ctrl+Alt+2",
            "Ctrl+,",
            "Ctrl+Z",
        ] {
            assert!(documented.iter().any(|d| d == key), "{key} is not in the reference");
        }
        let gmail: Vec<String> = help_sections(Scheme::Gmail)
            .into_iter()
            .flat_map(|(_, rows)| rows.into_iter().map(|(key, _)| key))
            .collect();
        for key in ["e", "#  or  Delete", "g  i", "g  h", "Shift+N  or  F5", "]  or  }"] {
            assert!(gmail.iter().any(|d| d == key), "{key} is not in Gmail's reference");
        }
        // Every documented line has a description.
        for scheme in [Scheme::Hylki, Scheme::Gmail] {
            for (_, rows) in help_sections(scheme) {
                for (key, what) in rows {
                    assert!(!key.trim().is_empty() && !what.trim().is_empty());
                }
            }
        }
    }

    /// The menus' entries follow a changed key, in submenus as well, and
    /// lose it when it is taken off.
    #[test]
    fn the_menus_follow_a_change() {
        use crate::ui::keymap::{bindings, held_assign, held_clear, Combo};
        crate::ui::keymap::set_key_changes(Default::default());
        let section = gtk::gio::Menu::new();
        section.append(Some("Focus Mode"), Some("app.focus-mode"));
        section.append_item(&keyed_item("Show Accounts", "app.show-accounts"));
        let layout = gtk::gio::Menu::new();
        layout.append_section(None, &section);
        let menu = gtk::gio::Menu::new();
        menu.append_submenu(Some("Layout"), &layout);
        let accel = || {
            section
                .item_attribute_value(1, "accel", None)
                .and_then(|v| v.get::<String>())
        };
        assert_eq!(accel().as_deref(), Some("<Control><Shift>a"));
        let accounts = bindings(Scheme::Hylki).find(|b| b.id == "show-accounts").unwrap();
        held_assign(accounts, Combo::parse("<Control>j").unwrap());
        rekey_menu(&menu);
        assert_eq!(accel().as_deref(), Some("<Control>j"));
        held_clear(accounts);
        rekey_menu(&menu);
        assert_eq!(accel(), None);
        assert_eq!((menu.n_items(), section.n_items()), (1, 2));
        // Every entry that shows a key has an action in the table.
        for action in KEYED_ITEMS {
            assert!(action_named(action).is_some(), "{action}");
        }
        crate::ui::keymap::set_key_changes(Default::default());
    }

    /// A key changed in Settings is the one the reference names (#803).
    #[test]
    fn the_reference_follows_a_change() {
        use crate::ui::keymap::{assign, bindings, held_assign, Combo};
        let mark_read = bindings(Scheme::Hylki)
            .find(|b| b.id == "mark-read")
            .unwrap();
        assign(Scheme::Hylki, mark_read, gtk::gdk::Key::r);
        let rows: Vec<(String, String)> = help_sections(Scheme::Hylki)
            .into_iter()
            .flat_map(|(_, rows)| rows)
            .collect();
        assert!(rows.iter().any(|(k, w)| k == "r" && w == "Mark as read"));
        assert!(rows.iter().any(|(k, w)| k == "Ctrl+R" && w == "Reply"));
        // A held one as well (#824).
        let archive = bindings(Scheme::Hylki).find(|b| b.id == "archive").unwrap();
        held_assign(archive, Combo::parse("<Control>e").unwrap());
        assert!(help_sections(Scheme::Hylki)
            .iter()
            .flat_map(|(_, rows)| rows)
            .any(|(k, w)| k == "a  or  Ctrl+E" && w == "Archive"));
        crate::ui::keymap::set_key_changes(Default::default());
    }
}
