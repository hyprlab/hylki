//! Saving the app's settings to disk.

use relm4::prelude::*;

use crate::config;
use crate::ui::contacts_page::ContactsPageInput;
use crate::ui::message_list::MessageListInput;
use crate::ui::message_view::MessageViewInput;

use super::model::AppModel;

impl AppModel {
    /// Persist all app settings together.
    pub(super) fn save_settings(&self) {
        // Kept from disk: Settings, OpenPGP writes these itself.
        let on_disk = config::load_privacy();
        config::save_privacy(config::PrivacyFile {
            allowed_senders: self.allowed_senders.clone(),
            auto_remote_content: self.auto_remote_content,
            remote_ahead: self.remote_ahead,
            clean_links: self.clean_links,
            gravatar: self.gravatar,
            avatars: self.avatars,
            own_mailbox_face: self.own_mailbox_face,
            contact_book: self.contact_book.clone(),
            tag_row_tint: self.tag_row_tint,
            sender_logos: self.sender_logos,
            date_style: self.date_style,
            clock_style: self.clock_style,
            fetch_interval_secs: self.fetch_interval_secs,
            push: self.push,
            metered_save_data: self.metered_save_data,
            blacklist: self.blacklist.clone(),
            threading: self.threading,
            threads_expanded: self.threads_expanded,
            thread_expansion: self.thread_expansion,
            thread_row_newest: self.thread_row_newest,
            thread_sort_replies: self.thread_sort_replies,
            thread_senders: self.thread_senders,
            thread_tree: self.thread_tree,
            thread_newest_first: self.thread_newest_first,
            fold_messages: self.fold_messages,
            always_show_recipients: self.always_show_recipients,
            fit_wide_mail: self.fit_wide_mail,
            pgp_labels: self.pgp_labels,
            key_lookup: on_disk.key_lookup,
            keyserver_lookup: on_disk.keyserver_lookup,
            reader_find_bottom: self.reader_find_bottom,
            single_message_card: self.single_message_card,
            reader_mode: self.reader_mode,
            reader_switch: self.reader_switch,
            theme_switch: self.theme_switch,
            account_chip: self.account_chip,
            desktop_icons: self.desktop_icons,
            reader_default: self.reader_default,
            reader_zoom: self.zoom_default,
            card_attachments: self.card_attachments,
            attached_messages: self.attached_messages,
            message_tabs: self.message_tabs_on,
            message_tabs_default_applied: true,
            attachment_drawer: self.drawer_enabled,
            previewer_pictures: self.previewer_pictures,
            confirm_thread_delete: self.confirm_thread_delete,
            message_theme: self.message_theme,
            override_fonts: self.override_fonts,
            reader_font: self.reader_font.clone(),
            override_colors: self.override_colors,
            plain_monospace: self.plain_monospace,
            prefer_plain: self.prefer_plain,
            plain_font: self.plain_font.clone(),
            notifications: self.notifications_enabled,
            notification_content: self.notification_content,
            notification_buttons: self.notification_buttons.to_list(),
            verification_codes: self.verification_codes.clone(),
            show_attachments: self.show_attachments,
            show_calendar: self.show_calendar,
            settings_open_accounts: self.settings_open_accounts,
            swipe_enabled: self.swipe_enabled,
            hover_actions: self.row_actions.on,
            hover_action_buttons: config::HoverAction::to_keys(&self.row_actions.buttons),
            actions_on_hover: self.row_actions.on_hover,
            actions_place: self.row_actions.place,
            swipe_reversed: self.swipe_reversed,
            swipe_sensitivity: self.swipe_sensitivity,
            compose_inline: self.compose_inline,
            compose_window_above: self.compose_window_above,
            reply_inline: self.reply_inline,
            reply_fields: self.reply_fields,
            compose_default_from: self.compose_default_from.clone(),
            paste_plain: self.paste_plain,
            return_paragraph: self.return_paragraph,
            toolbar_expanded: self.toolbar_expanded,
            compose_font: self.compose_font.clone(),
            compose_font_size: self.compose_font_size,
            compose_zoom: self.compose_zoom,
            composer_theme: self.composer_theme,
            print: self.print_options,
            // Both are written: the boolean is what an older version reads.
            compose_plain: self.compose_format == config::ComposeFormat::Plain,
            compose_format: Some(self.compose_format),
            follow_plain: self.follow_plain,
            ask_plain_switch: self.ask_plain_switch,
            reply_position: self.reply_position,
            signature_position: self.signature_position,
            signature_dashes: self.signature_dashes,
            fold_quote: self.fold_quote,
            reply_header: self.reply_header.clone(),
            undo_send_secs: self.undo_send_secs,
            discard_notice: self.discard_notice,
            ask_empty_subject: self.ask_empty_subject,
            attachment_keywords: self.attachment_keywords.clone(),
            spellcheck: self.spellcheck,
            // Every save is after the first load, which applied it.
            single_card_default_applied: true,
            spellcheck_langs: self.spellcheck_langs.clone(),
            preview_lines: self.preview_lines,
            list_layout: self.list_layout,
            list_columns: config::ListColumn::to_keys(&self.list_columns),
            list_headings: self.list_headings,
            list_column_scroll: self.list_column_scroll,
            list_group_by_date: self.list_group == config::ListGrouping::Date,
            list_group: self.list_group.key().to_string(),
            list_groups: self.list_groups.clone(),
            list_pills_below: self.list_pills_below,
            list_follows_window: self.mail_split.follows(),
            list_sort: self.list_sort.0.to_string(),
            list_sort_reversed: self.list_sort.1,
            list_sorts: self.list_sorts.clone(),
            list_recipients: self.list_recipients.clone(),
            list_folded_days: self.list_folded_days.clone(),
            mail_ages: self.mail_ages.clone(),
            date_groups_default_applied: true,
            list_search_open: self.list_search_open,
            list_recent_button: self.list_recent_button,
            contacts_search_open: self.contacts_search_open,
            contact_names: self.contact_names,
            reply_to_sender: self.reply_to_sender,
            duck_addresses: self.duck_addresses,
            list_search_bottom: self.list_search_bottom,
            list_bulk_bar_bottom: self.list_bulk_bar_bottom,
            list_search_start: self.list_search_start,
            toolbar_fold_right: self.toolbar_fold_right,
            new_install_look_applied: true,
            list_column_widths: config::list_column_widths_to(&self.list_column_widths),
            single_key_shortcuts: self.single_key.get(),
            gmail_keys: self.gmail_keys.get(),
            key_changes: crate::ui::keymap::key_changes(),
            keep_downloads_days: self.keep_downloads_days,
            run_in_background: self.run_in_background.get(),
            autostart: self.autostart,
            start_fullscreen: self.start_fullscreen,
            reading_pane: self.reading_pane,
            tray: self.tray_enabled,
            tray_icon: self.tray_icon,
            tray_mail: self.tray_mail,
            launcher_count: self.launcher_badge != config::LauncherBadge::Off,
            launcher_badge: Some(self.launcher_badge),
            show_remote_banner: self.show_remote_banner,
            show_spoof_banner: self.show_spoof_banner,
            receipts: self.receipts,
            request_receipts: self.request_receipts,
            returned_receipts: self.returned_receipts,
            notify_receipts: self.notify_receipts,
            sidebar_hover_expand: self.sidebar_hover_expand,
            remember_sidebar: self.remember_sidebar,
            remember_rail: self.remember_rail,
            rail_dots: self.rail_dots,
            seen_counts: self.seen_counts,
            message_totals: self.message_totals,
            trash_junk_unread: self.trash_junk_unread,
            trash_mark_read: self.trash_mark_read,
            compose_button: self.compose_button,
            refresh_bottom: self.refresh_bottom,
            rail_hold_lists: self.rail_hold_lists,
            rail_fold: self.rail_fold,
            app_theme: self.app_theme,
            text_scale: self.text_scale,
            theme: self.theme.clone(),
            show_unified: self.show_unified_pref,
            unified_enabled: self.unified_enabled,
            unified_chip: self.unified_chips.all_inboxes,
            unified_chips: self.unified_chips,
            unified_kinds: self.unified_kinds,
            show_accounts: self.show_accounts,
            account_rail: self.account_rail,
            account_rail_default_applied: true,
            hover_button_default_applied: true,
            // Favorites, Filters and Tags are not given a style or a place
            // any more: above the accounts, drawn like the unified rows.
            section_style: config::SectionStyle::Unified,
            filtered_placement: config::SectionPlacement::AboveAccounts,
            tags_placement: config::SectionPlacement::AboveAccounts,
            favorites_placement: config::SectionPlacement::AboveAccounts,
            favorites_enabled: self.favorites_enabled,
            filters_enabled: self.filters_enabled,
            tags_enabled: self.tags_enabled,
            // Contacts is not chosen a place any more: a button of the
            // sidebar's foot, or the rail's.
            contacts_placement: config::SectionPlacement::Footer,
            contacts_enabled: self.contacts_enabled,
            contacts_footer_default_applied: true,
            chevrons_left: self.chevrons_left,
            account_click_folds: self.account_click_folds,
            console_mode: self.console_mode,
            status_bar_top: self.status_bar_top,
            read_mark: self.read_mark,
            files_action: self.files_prefs.action,
            files_large: self.files_prefs.large,
            files_limit_mb: self.files_prefs.limit_mb,
            link_browser: self.link_browser.clone(),
            start_view: self.start_view,
            folder_sort: self.folder_sort,
            assistant: self.assistant_policy.clone(),
        });
    }

    pub(super) fn push_settings_to_children(&self) {
        self.message_view
            .emit(MessageViewInput::SetReadMark(self.read_mark));
        self.message_list
            .emit(MessageListInput::SetGravatar(self.gravatar));
        self.message_list
            .emit(MessageListInput::SetAvatars(self.list_avatars()));
        // The formatter is a free function, so the preference has to be handed to
        // it before anything draws a date.
        self.message_list
            .emit(MessageListInput::SetSenderLogos(self.sender_logos));
        crate::ui::message_view::set_face_tiers(self.gravatar, self.sender_logos);
        crate::ui::message_view::set_clean_links(self.clean_links);
        crate::mail::verification_code::set_settings(&self.verification_codes);
        crate::desktop::previewer::set_pictures(self.previewer_pictures);
        crate::datefmt::set_style(self.date_style, self.clock_style);
        crate::ui::print_preview::set_options(self.print_options);
        self.message_list.emit(MessageListInput::SetLook {
            avatars: self.list_avatars(),
            preview_lines: self.list_preview_lines(),
            subject: self.list_show_subject(),
            animate: false,
        });
        self.push_list_marks();
        self.message_list
            .emit(MessageListInput::SetPillsBelow(self.list_pills_below_now()));
        self.message_view.emit(MessageViewInput::SetFoldLook {
            preview_lines: self.list_preview_lines(),
        });
        self.push_single_line();
        self.message_list
            .emit(MessageListInput::SetColumns(self.list_columns.clone()));
        self.message_list
            .emit(MessageListInput::SetHeadings(self.list_headings_now()));
        self.message_list
            .emit(MessageListInput::SetColumnScroll(self.list_column_scroll));
        self.message_list
            .emit(MessageListInput::SetSearchPinned(self.list_search_open));
        self.push_list_bars();
        self.contacts_page.emit(ContactsPageInput::SetSearchPinned(
            self.contacts_search_open,
        ));
        self.message_list.emit(MessageListInput::SetColumnWidths(
            self.list_column_widths.clone(),
        ));
        self.apply_view_sort();
        self.message_list
            .emit(MessageListInput::SetThreading(self.threading));
        self.message_list
            .emit(MessageListInput::SetThreadExpansion(self.thread_expansion));
        self.message_list
            .emit(MessageListInput::SetThreadRowNewest(self.thread_row_newest));
        self.message_list
            .emit(MessageListInput::SetThreadSortReplies(self.thread_sort_replies));
        self.message_list
            .emit(MessageListInput::SetThreadSenders(self.thread_senders));
        self.message_list
            .emit(MessageListInput::SetThreadTree(self.thread_tree));
        self.message_list
            .emit(MessageListInput::SetThreadsExpanded(self.threads_expanded));
        self.message_view.emit(MessageViewInput::SetContentTheme(
            self.message_theme.dark_override(),
        ));
        self.message_view
            .emit(MessageViewInput::SetReaderStyle(self.reader_style()));
        self.message_view
            .emit(MessageViewInput::SetAlwaysShowRecipients(
                self.always_show_recipients,
            ));
        self.message_view
            .emit(MessageViewInput::SetPgpLabels(self.pgp_labels));
        self.message_view
            .emit(MessageViewInput::SetFitWide(self.fit_wide_mail));
        self.message_view
            .emit(MessageViewInput::SetFindBottom(self.reader_find_bottom));
        self.message_view
            .emit(MessageViewInput::SetSingleMessageCard(
                self.single_message_card,
            ));
        self.message_view
            .emit(MessageViewInput::SetFoldMessages(self.fold_messages));
        self.message_view.emit(MessageViewInput::SetReaderMode(
            self.effective_reader_mode(),
        ));
        self.message_view
            .emit(MessageViewInput::SetZoomDefault(self.zoom_default));
        self.message_view.emit(MessageViewInput::SetZoom(self.zoom));
        self.message_view
            .emit(MessageViewInput::SetReaderSwitchShown(self.reader_switch));
        self.message_view
            .emit(MessageViewInput::SetThemeSwitchShown(self.theme_switch));
        self.message_view
            .emit(MessageViewInput::SetAccountChipShown(self.account_chip));
        self.message_view.emit(MessageViewInput::SetReaderDefault(
            self.effective_reader_default(),
        ));
        self.message_view
            .emit(MessageViewInput::SetCardAttachmentsShown(
                self.card_attachments,
            ));
        self.message_view
            .emit(MessageViewInput::SetAttachedShown(self.attached_messages));
        self.message_view
            .emit(MessageViewInput::SetAttachmentDrawer(self.drawer_enabled));
        self.message_view
            .emit(MessageViewInput::SetUnsubscribed(self.unsubscribed_map()));
        self.message_view
            .emit(MessageViewInput::SetIdentities(self.identities_map()));
        self.message_view.emit(MessageViewInput::SetInviteAnswers(
            self.invite_answers_map(),
        ));
    }
}
