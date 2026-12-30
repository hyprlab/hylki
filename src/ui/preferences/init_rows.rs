//! Filling a settings page's rows from the saved values when the page is
//! first built (see `lazy`).

use super::choices::{list_layout_index, start_view_index};
use super::rows::no_truncate;
use super::*;
use crate::ui::keymap::{follow, held_is_default, Command, Shortcut};

/// A subtitle that names `command`'s key, shown while it has the key it came
/// with.
pub(super) fn default_key_subtitle(
    row: &(impl IsA<adw::ActionRow> + IsA<gtk::Widget>),
    command: Command,
    text: fn() -> String,
) {
    follow(row, move |row| {
        let named = held_is_default(Shortcut::Run(command));
        row.set_subtitle(&if named { text() } else { String::new() });
    });
}

impl Preferences {
    /// Settings → General: mail checks, alerts, verification codes and the new-mail sound.
    pub(super) fn init_general_page(&mut self, p: &GeneralPage, init: &PrefInit) {
        no_truncate(&p.fetch_row);
        // Mail-check interval combo.
        // "Every minute" also names a recurrence. Its translation can include {n} even for one minute.
        let labels_owned: Vec<String> = FETCH_INTERVALS
            .iter()
            .map(|(label, seconds)| i18n_f(label, &[("n", &(seconds / 60).to_string())]))
            .collect();
        let labels: Vec<&str> = labels_owned.iter().map(String::as_str).collect();
        p.fetch_row.set_model(Some(&gtk::StringList::new(&labels)));
        let selected = FETCH_INTERVALS
            .iter()
            .position(|(_, secs)| *secs == init.fetch_interval_secs)
            .unwrap_or(0);
        p.fetch_row.set_selected(selected as u32);
        p.push_row.set_active(init.push);
        p.metered_row.set_active(init.metered_save_data);
        p.notifications_row.set_active(init.notifications);
        p.notification_content_row
            .set_active(init.notification_content);
        p.notify_receipts_row.set_active(init.notify_receipts);
        p.codes_row.set_active(init.verification_codes.enabled);
        p.codes_notify_row
            .set_active(init.verification_codes.always_notify);
        no_truncate(&p.codes_after_copy_row);
        p.codes_after_copy_row
            .set_selected(super::choices::after_copy_index(
                init.verification_codes.after_copy,
            ));
        p.codes_ignored_row
            .set_text(&init.verification_codes.senders_text());
        // Set before the handlers can act on it: the self already holds
        // these values, so the echo is ignored rather than played.
        p.sound_row.set_active(self.sound.enabled);
        let labels_owned: Vec<String> = sound_labels();
        let labels: Vec<&str> = labels_owned.iter().map(String::as_str).collect();
        p.sound_choice_row
            .set_model(Some(&gtk::StringList::new(&labels)));
        p.sound_choice_row
            .set_selected(sound_index(&self.sound.sound));
        p.sound_focused_row.set_active(self.sound.when_focused);
        p.notify_mark_read_row
            .set_active(init.notification_buttons.mark_read);
        p.notify_archive_row
            .set_active(init.notification_buttons.archive);
        p.notify_delete_row
            .set_active(init.notification_buttons.delete);
        p.notify_reply_row
            .set_active(init.notification_buttons.reply);
        p.notify_forward_row
            .set_active(init.notification_buttons.forward);
        p.notify_spam_row.set_active(init.notification_buttons.spam);
    }

    /// Settings → Privacy.
    pub(super) fn init_privacy_page(&mut self, p: &PrivacyPage, init: &PrefInit) {
        p.auto_remote_content_row
            .set_active(init.auto_remote_content);
        p.remote_ahead_row.set_active(init.remote_ahead);
        p.clean_links_row.set_active(init.clean_links);
        p.show_remote_banner_row.set_active(init.show_remote_banner);
        p.show_spoof_banner_row.set_active(init.show_spoof_banner);
        no_truncate(&p.receipts_row);
        p.receipts_row
            .set_selected(super::choices::receipts_index(init.receipts));
        p.gravatar_row.set_active(init.gravatar);
        p.sender_logos_row.set_active(init.sender_logos);
    }

    /// Settings → Sidebar: the unified section, placements, start view, folder
    /// order and the icon rail.
    pub(super) fn init_sidebar_page(&mut self, p: &SidebarPage, init: &PrefInit) {
        for row in [
            &p.chevron_side_row,
            &p.start_view_row,
            &p.folder_sort_row,
            &p.refresh_place_row,
        ] {
            no_truncate(row);
        }
        follow(&p.show_accounts_row, |row| {
            row.set_subtitle(&if held_is_default(Shortcut::Run(Command::Accounts)) {
                i18n("Off leaves only the unified section. Toggle with Ctrl+Shift+A or the main menu.")
            } else {
                i18n("Off leaves only the unified section.")
            });
        });
        p.show_attachments_row.set_active(init.show_attachments);
        p.show_unified_row.set_active(init.show_unified);
        p.unified_chip_all_inboxes_row
            .set_active(init.unified_chips.all_inboxes);
        p.unified_chip_starred_row
            .set_active(init.unified_chips.starred);
        p.unified_chip_drafts_row
            .set_active(init.unified_chips.drafts);
        p.unified_chip_archive_row
            .set_active(init.unified_chips.archive);
        p.unified_chip_junk_row.set_active(init.unified_chips.junk);
        p.unified_chip_trash_row
            .set_active(init.unified_chips.trash);
        p.unified_chip_snoozed_row
            .set_active(init.unified_chips.snoozed);
        p.unified_starred_row.set_active(init.unified_kinds.starred);
        p.unified_sent_row.set_active(init.unified_kinds.sent);
        p.unified_drafts_row.set_active(init.unified_kinds.drafts);
        p.unified_archive_row.set_active(init.unified_kinds.archive);
        p.unified_junk_row.set_active(init.unified_kinds.junk);
        p.unified_trash_row.set_active(init.unified_kinds.trash);
        p.unified_snoozed_row.set_active(init.unified_kinds.snoozed);
        for (row, on) in [
            (&p.favorites_row, init.favorites_enabled),
            (&p.filters_row, init.filters_enabled),
            (&p.tags_row, init.tags_enabled),
        ] {
            row.set_active(on);
        }
        p.refresh_place_row.set_model(Some(&gtk::StringList::new(&[
            i18n("Top of the sidebar").as_str(),
            i18n("Bottom of the sidebar").as_str(),
        ])));
        p.refresh_place_row
            .set_selected(u32::from(init.refresh_bottom));
        p.start_view_row.set_model(Some(&gtk::StringList::new(&[
            i18n("All Inboxes").as_str(),
            i18n("The last account’s inbox").as_str(),
            i18n("The last folder").as_str(),
        ])));
        p.start_view_row
            .set_selected(start_view_index(init.start_view));
        let sort_labels: Vec<String> = crate::config::FolderSort::ALL
            .iter()
            .map(|s| s.label())
            .collect();
        let sort_labels: Vec<&str> = sort_labels.iter().map(String::as_str).collect();
        p.folder_sort_row
            .set_model(Some(&gtk::StringList::new(&sort_labels)));
        p.folder_sort_row.set_selected(init.folder_sort.index());
        p.chevron_side_row.set_model(Some(&gtk::StringList::new(&[
            i18n("Left").as_str(),
            i18n("Right").as_str(),
        ])));
        p.chevron_side_row
            .set_selected(if init.chevrons_left { 0 } else { 1 });
        p.account_click_row.set_active(init.account_click_folds);
        p.sidebar_hover_expand_row
            .set_active(init.sidebar_hover_expand);
        p.remember_sidebar_row.set_active(init.remember_sidebar);
        p.remember_rail_row.set_active(init.remember_rail);
        p.rail_dots_row.set_active(init.rail_dots);
        p.seen_counts_row.set_active(init.seen_counts);
        p.message_totals_row.set_active(init.message_totals);
        p.trash_junk_unread_row.set_active(init.trash_junk_unread);
        p.rail_hold_lists_row.set_active(init.rail_hold_lists);
        p.rail_fold_row.set_enable_expansion(init.rail_fold.enabled);
        // Unread counts and Fold up expanded items start folded each
        // launch and stay as they are left for the rest of the session,
        // a rebuilt Settings window included. Switching expansion on opens
        // a row, so its state is set after that.
        for (row, i) in [(&p.unified_chips_row, 0), (&p.rail_fold_row, 1)] {
            row.set_expanded(SESSION_OPEN.with(|o| o.get()[i]));
            row.connect_expanded_notify(move |row| {
                SESSION_OPEN.with(|o| {
                    let mut open = o.get();
                    open[i] = row.is_expanded();
                    o.set(open);
                });
            });
        }
        p.rail_fold_accounts_row.set_active(init.rail_fold.accounts);
        p.rail_fold_all_inboxes_row
            .set_active(init.rail_fold.all_inboxes);
        p.rail_fold_starred_row.set_active(init.rail_fold.starred);
        p.rail_fold_sent_row.set_active(init.rail_fold.sent);
        p.rail_fold_drafts_row.set_active(init.rail_fold.drafts);
        p.rail_fold_archive_row.set_active(init.rail_fold.archive);
        p.rail_fold_junk_row.set_active(init.rail_fold.junk);
        p.rail_fold_trash_row.set_active(init.rail_fold.trash);
        p.rail_fold_snoozed_row.set_active(init.rail_fold.snoozed);
        p.rail_fold_filtered_row.set_active(init.rail_fold.filtered);
        p.rail_fold_tags_row.set_active(init.rail_fold.tags);
    }

    /// Settings → Message List, its columns and actions editors among it.
    pub(super) fn init_list_page(
        &mut self,
        p: &ListPage,
        init: &PrefInit,
        sender: &ComponentSender<Self>,
    ) {
        no_truncate(&p.preview_lines_row);
        p.avatars_row.set_active(init.avatars);
        p.own_mailbox_face_row.set_active(init.own_mailbox_face);
        p.tag_row_tint_row.set_active(init.tag_row_tint);
        let preview_labels_owned = [
            i18n("Off"),
            i18n("1 line"),
            i18n("2 lines"),
            i18n("3 lines"),
        ];
        let preview_labels: Vec<&str> = preview_labels_owned.iter().map(String::as_str).collect();
        p.preview_lines_row
            .set_model(Some(&gtk::StringList::new(&preview_labels)));
        p.preview_lines_row.set_selected(init.preview_lines.min(3));
        p.list_layout_row.set_model(Some(&gtk::StringList::new(&[
            &i18n("Cards"),
            &i18n("Single line"),
            &i18n("Automatic"),
        ])));
        no_truncate(&p.list_layout_row);
        p.list_headings_row.set_active(init.list_headings);
        p.list_fit_row.set_active(!init.list_column_scroll);
        let groupings = crate::config::ListGrouping::ALL;
        let labels = groupings.map(|g| g.label());
        p.group_by_row
            .set_model(Some(&gtk::StringList::new(&labels.each_ref().map(|l| l.as_str()))));
        no_truncate(&p.group_by_row);
        let at = groupings.iter().position(|g| *g == init.list_group);
        p.group_by_row.set_selected(at.unwrap_or(0) as u32);
        p.pills_below_row.set_active(init.list_pills_below);
        p.list_follows_window_row
            .set_active(init.list_follows_window);
        p.list_search_open_row.set_active(init.list_search_open);
        p.list_recent_button_row
            .set_active(init.list_recent_button);
        for (row, bottom) in [
            (&p.list_search_place_row, init.list_search_bottom),
            (&p.list_bulk_place_row, init.list_bulk_bar_bottom),
        ] {
            row.set_model(Some(&gtk::StringList::new(&[
                &i18n("Top of the list"),
                &i18n("Bottom of the list"),
            ])));
            row.set_selected(u32::from(bottom));
            no_truncate(row);
        }
        self.search_start_row = Some(p.list_search_start_row.clone());
        self.fill_search_start_row();
        no_truncate(&p.list_search_start_row);
        p.list_layout_row
            .set_selected(list_layout_index(init.list_layout));
        p.swipe_enabled_row.set_active(init.swipe_enabled);
        p.swipe_reversed_row.set_active(init.swipe_reversed);
        let actions = &init.row_actions;
        p.row_actions_row.set_active(actions.on);
        p.actions_on_hover_row.set_active(actions.on_hover);
        p.actions_place_row.set_model(Some(&gtk::StringList::new(&[
            &i18n("Under the text"),
            &i18n("Left"),
            &i18n("Right"),
        ])));
        p.actions_place_row.set_selected(
            crate::config::ActionsPlace::ALL
                .iter()
                .position(|place| *place == actions.place)
                .unwrap_or(0) as u32,
        );
        no_truncate(&p.actions_place_row);

        // Trackpad swipe sensitivity: 1 (libadwaita's own, far too long a
        // swipe for most trackpads) to 10, in half steps.
        let adj = gtk::Adjustment::new(
            init.swipe_sensitivity,
            crate::config::SWIPE_SENSITIVITY_MIN,
            crate::config::SWIPE_SENSITIVITY_MAX,
            0.5,
            1.0,
            0.0,
        );
        p.swipe_sensitivity_row.set_digits(1);
        p.swipe_sensitivity_row.set_adjustment(Some(&adj));
        self.column_editor = Some(ColumnEditor::build(&p.column_editor_box, sender));
        self.columns_group = Some(p.columns_group.clone().upcast());
        self.rebuild_column_chips();
        self.hover_editor = Some(HoverEditor::build(
            &p.actions_group,
            &p.actions_place_row,
            sender,
        ));
        self.rebuild_hover_chips();
    }

    /// Settings → Appearance: the theme and app-icon galleries, the themes
    /// and text size, and the reader toolbar editor.
    pub(super) fn init_appearance_page(
        &mut self,
        p: &AppearancePage,
        init: &PrefInit,
        sender: &ComponentSender<Self>,
    ) {
        for row in [&p.app_theme_row, &p.text_scale_row, &p.settings_open_row] {
            no_truncate(row);
        }
        // Theme: title in the row's own voice, the gallery beneath — the
        // same shape as the app-icon row under it. A pick goes straight
        // out and is painted at once.
        {
            let body = gtk::Box::new(gtk::Orientation::Vertical, 4);
            body.set_margin_top(12);
            body.set_margin_bottom(12);
            body.set_margin_start(12);
            body.set_margin_end(12);
            let title = gtk::Label::new(Some(i18n("Theme").as_str()));
            title.set_halign(gtk::Align::Start);
            title.set_xalign(0.0);
            body.append(&title);
            let s = sender.clone();
            let gallery = crate::ui::theme_picker::gallery(
                &init.theme,
                std::rc::Rc::new(move |id: &str| {
                    let _ = s.output(PrefOutput::SetTheme(id.to_string()));
                }),
            );
            gallery.set_margin_top(10);
            body.append(&gallery);
            p.theme_row.set_child(Some(&body));
        }

        // App icon: title in the row's own voice, the gallery beneath.
        // Picks go straight out; the app applies and offers the restart.
        {
            let body = gtk::Box::new(gtk::Orientation::Vertical, 4);
            body.set_margin_top(12);
            body.set_margin_bottom(8);
            body.set_margin_start(12);
            body.set_margin_end(12);
            let title = gtk::Label::new(Some(i18n("App icon").as_str()));
            title.set_halign(gtk::Align::Start);
            title.set_xalign(0.0);
            body.append(&title);
            // An icon set outside Hylki stays until a pick here (#252): say
            // so, and ring no tile, since none of them is what shows.
            let custom = crate::desktop::app_icon::custom_icon().is_some();
            let note = gtk::Label::new(Some(
                i18n("The launcher shows an icon set elsewhere. Picking one here replaces it.")
                    .as_str(),
            ));
            note.add_css_class("dim-label");
            note.add_css_class("caption");
            note.set_halign(gtk::Align::Start);
            note.set_xalign(0.0);
            note.set_wrap(true);
            note.set_visible(custom);
            body.append(&note);
            p.app_icon_row.set_child(Some(&body));
            // The icon gallery decodes the whole catalogue; it fills in a
            // moment after the window is up rather than holding it back.
            let s = sender.clone();
            let app_icon = if custom {
                String::new()
            } else {
                init.app_icon.clone()
            };
            gtk::glib::idle_add_local_full(gtk::glib::Priority::LOW, move || {
                let s = s.clone();
                let note = note.clone();
                let strip = crate::ui::icon_picker::strip(
                    &app_icon,
                    56,
                    std::rc::Rc::new(move |id: &str| {
                        note.set_visible(false);
                        let _ = s.output(PrefOutput::SetAppIcon(id.to_string()));
                    }),
                );
                strip.set_margin_top(6);
                body.append(&strip);
                gtk::glib::ControlFlow::Break
            });
        }
        p.desktop_icons_row.set_active(init.desktop_icons);
        p.toolbar_fold_row.set_active(init.toolbar_fold_right);

        // Message-content appearance combo.
        let app_theme_labels_owned: Vec<String> = APP_THEMES.iter().map(|(l, _)| i18n(l)).collect();
        let app_theme_labels: Vec<&str> =
            app_theme_labels_owned.iter().map(String::as_str).collect();
        p.app_theme_row
            .set_model(Some(&gtk::StringList::new(&app_theme_labels)));
        let app_theme_sel = APP_THEMES
            .iter()
            .position(|(_, t)| *t == init.app_theme)
            .unwrap_or(0);
        p.app_theme_row.set_selected(app_theme_sel as u32);
        let text_scale_labels_owned: Vec<String> = crate::desktop::text_scale::STEPS
            .iter()
            .map(|p| match p {
                100 => i18n("Default"),
                p => i18n_f("{percent}%", &[("percent", &p.to_string())]),
            })
            .collect();
        let text_scale_labels: Vec<&str> =
            text_scale_labels_owned.iter().map(String::as_str).collect();
        p.text_scale_row
            .set_model(Some(&gtk::StringList::new(&text_scale_labels)));
        let text_scale_sel = crate::desktop::text_scale::STEPS
            .iter()
            .position(|p| *p == init.text_scale)
            .unwrap_or(1);
        p.text_scale_row.set_selected(text_scale_sel as u32);

        p.settings_open_row.set_model(Some(&gtk::StringList::new(&[
            i18n("Settings").as_str(),
            i18n("Accounts").as_str(),
        ])));
        p.settings_open_row
            .set_selected(if init.settings_open_accounts { 1 } else { 0 });
        self.toolbar_editor = Some(ToolbarEditor::build(&p.toolbar_editor_box, sender));
        let editor_box = &p.toolbar_editor_box;
        editor_box.reorder_child_after(&p.toolbar_fold_list, editor_box.last_child().as_ref());
        // The toolbar editor's zones want a row of seven chips: the page's
        // column is 40px wider than the stock preferences clamp allows.
        widen_page(p.page.upcast_ref(), 640);
        self.rebuild_toolbar_chips();
    }

    /// Settings → Date & Time.
    pub(super) fn init_datetime_page(&mut self, p: &DateTimePage, init: &PrefInit) {
        for row in [&p.date_style_row, &p.clock_style_row] {
            no_truncate(row);
        }
        // Date and clock combos.
        let date_labels_owned: Vec<String> = DATE_STYLES.iter().map(|(l, _)| i18n(l)).collect();
        let date_labels: Vec<&str> = date_labels_owned.iter().map(String::as_str).collect();
        p.date_style_row
            .set_model(Some(&gtk::StringList::new(&date_labels)));
        p.date_style_row.set_selected(
            DATE_STYLES
                .iter()
                .position(|(_, s)| *s == init.date_style)
                .unwrap_or(0) as u32,
        );
        let clock_labels_owned: Vec<String> = CLOCK_STYLES.iter().map(|(l, _)| i18n(l)).collect();
        let clock_labels: Vec<&str> = clock_labels_owned.iter().map(String::as_str).collect();
        p.clock_style_row
            .set_model(Some(&gtk::StringList::new(&clock_labels)));
        p.clock_style_row.set_selected(
            CLOCK_STYLES
                .iter()
                .position(|(_, s)| *s == init.clock_style)
                .unwrap_or(0) as u32,
        );
    }

    /// Settings → System: language and renderer, running in the background,
    /// the tray, keyboard shortcuts, downloaded mail, and Files and Links.
    pub(super) fn init_system_page(
        &mut self,
        p: &SystemPage,
        init: &PrefInit,
        sender: &ComponentSender<Self>,
    ) {
        for row in [
            &p.tray_icon_row,
            &p.launcher_badge_row,
            &p.language_row,
            &p.renderer_row,
        ] {
            no_truncate(row);
        }
        hide_edit_icon(p.nautilus_cmd_row.upcast_ref());

        // Language combo: the system's, then every catalogue shipped.
        let choices = language_choices();
        let lang_labels: Vec<&str> = choices.iter().map(|(l, _)| l.as_str()).collect();
        p.language_row
            .set_model(Some(&gtk::StringList::new(&lang_labels)));
        p.language_row.set_selected(
            choices
                .iter()
                .position(|(_, c)| *c == init.language)
                .unwrap_or(0) as u32,
        );

        p.renderer_row.set_model(Some(&gtk::StringList::new(&[
            &i18n("Automatic"),
            "Vulkan",
            "OpenGL",
            &i18n("Software"),
        ])));
        let renderer = crate::config::load_renderer();
        p.renderer_row
            .set_selected(RENDERERS.iter().position(|r| *r == renderer).unwrap_or(0) as u32);
        p.background_row.set_active(init.run_in_background);
        p.autostart_row.set_active(init.autostart);
        p.fullscreen_row.set_active(init.start_fullscreen);
        default_key_subtitle(&p.fullscreen_row, Command::Fullscreen, || {
            i18n("F11 switches fullscreen on and off.")
        });
        // Starting at login only means anything if Hylki stays running.
        p.autostart_row.set_sensitive(init.run_in_background);
        {
            let autostart_row = p.autostart_row.clone();
            p.background_row.connect_active_notify(move |row| {
                autostart_row.set_sensitive(row.is_active());
            });
        }
        p.tray_row.set_active(init.tray);
        let tray_icon_labels_owned: Vec<String> = TRAY_ICONS.iter().map(|(l, _)| i18n(l)).collect();
        let tray_icon_labels: Vec<&str> =
            tray_icon_labels_owned.iter().map(String::as_str).collect();
        p.tray_icon_row
            .set_model(Some(&gtk::StringList::new(&tray_icon_labels)));
        let tray_icon_sel = TRAY_ICONS
            .iter()
            .position(|(_, t)| *t == init.tray_icon)
            .unwrap_or(0);
        p.tray_icon_row.set_selected(tray_icon_sel as u32);
        p.tray_mail_row.set_active(init.tray_mail);
        let badge_labels: Vec<String> = LAUNCHER_BADGES.iter().map(|(l, _)| i18n(l)).collect();
        let badge_labels: Vec<&str> = badge_labels.iter().map(String::as_str).collect();
        p.launcher_badge_row
            .set_model(Some(&gtk::StringList::new(&badge_labels)));
        let badge_sel = LAUNCHER_BADGES
            .iter()
            .position(|(_, b)| *b == init.launcher_badge)
            .unwrap_or(1);
        p.launcher_badge_row.set_selected(badge_sel as u32);
        // The icon choice and the menu's mail list only mean anything with
        // a tray icon shown.
        p.tray_icon_row.set_sensitive(init.tray);
        p.tray_mail_row.set_sensitive(init.tray);
        {
            let tray_icon_row = p.tray_icon_row.clone();
            let tray_mail_row = p.tray_mail_row.clone();
            p.tray_row.connect_active_notify(move |row| {
                tray_icon_row.set_sensitive(row.is_active());
                tray_mail_row.set_sensitive(row.is_active());
            });
        }
        p.single_key_row.set_active(init.single_key_shortcuts);
        p.gmail_keys_row.set_active(init.gmail_keys);
        // Gmail's keys are a kind of single-key shortcut, so they mean
        // nothing with those off (#392): the switch keeps its state but
        // greys out, as the tray's own options do.
        p.single_key_row
            .bind_property("active", &p.gmail_keys_row, "sensitive")
            .sync_create()
            .build();
        {
            // The keys the editor changes are the scheme's the Gmail
            // switch shows now; each change is saved as it is made (#803).
            let gmail = p.gmail_keys_row.clone();
            let s = sender.clone();
            p.keys_editor_row.connect_activated(move |row| {
                let scheme = if gmail.is_active() {
                    crate::ui::keymap::Scheme::Gmail
                } else {
                    crate::ui::keymap::Scheme::Hylki
                };
                let s = s.clone();
                super::keys_editor::open(row, scheme, move || {
                    let _ = s.output(PrefOutput::KeysChanged);
                });
            });
        }
        p.keep_downloads_row.set_model(Some(&gtk::StringList::new(&[
            &i18n("Always"),
            &i18n("A year"),
            &i18n("90 days"),
            &i18n("30 days"),
        ])));
        p.keep_downloads_row.set_selected(
            KEEP_DOWNLOADS_DAYS
                .iter()
                .position(|d| *d == init.keep_downloads_days)
                .unwrap_or(0) as u32,
        );
        p.console_mode_row.set_active(init.console_mode);
        p.status_bar_row.set_model(Some(&gtk::StringList::new(&[
            &i18n("Bottom of the window"),
            &i18n("Top of the window"),
        ])));
        p.status_bar_row
            .set_selected(u32::from(init.status_bar_top));
        p.files_action_row.set_model(Some(&gtk::StringList::new(&[
            i18n("Ask each time").as_str(),
            i18n("A new message").as_str(),
            i18n("A draft you pick").as_str(),
            i18n("A reply to a message you pick").as_str(),
        ])));
        no_truncate(&p.files_action_row);
        p.files_action_row
            .set_selected(files_action_index(self.files.action));
        p.files_large_row.set_model(Some(&gtk::StringList::new(&[
            i18n("Ask each time").as_str(),
            i18n("Attach them anyway").as_str(),
            i18n("Upload to cloud storage and link them").as_str(),
        ])));
        no_truncate(&p.files_large_row);
        p.files_large_row
            .set_selected(files_large_index(self.files.large));
        p.files_limit_row.set_value(self.files.limit_mb as f64);
        self.keys_editor_row = Some(p.keys_editor_row.clone());
        self.files_rows = Some((
            p.files_action_row.clone(),
            p.files_large_row.clone(),
            p.files_limit_row.clone(),
        ));
        // The links combo: the desktop's own default, the chooser, then every
        // browser this process can launch.
        {
            let mut labels: Vec<String> = vec![i18n("System default"), i18n("Ask each time")];
            labels.extend(self.browsers.iter().map(|b| b.name.clone()));
            let refs: Vec<&str> = labels.iter().map(String::as_str).collect();
            p.link_browser_row
                .set_model(Some(&gtk::StringList::new(&refs)));
            no_truncate(&p.link_browser_row);
            p.link_browser_row
                .set_selected(link_browser_index(&self.browsers, &init.link_browser));
            widen_combo_value(&p.link_browser_row, 50);
            let s = sender.clone();
            p.link_browser_row.connect_selected_notify(move |row| {
                s.input(PrefInput::ChangeLinkBrowser(row.selected()));
            });
        }
    }
}
