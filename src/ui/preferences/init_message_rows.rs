//! Filling the conversations, reading and composing pages' rows when
//! they are first built (see `lazy`).

use super::choices::{
    compose_format_index, fold_messages_index, read_mark_index, reader_default_index,
    reply_position_index, signature_position_index,
};
use super::rows::no_truncate;
use super::*;

impl Preferences {
    /// Settings → Conversations.
    pub(super) fn init_conversations_page(&mut self, p: &ConversationsPage, init: &PrefInit) {
        p.threading_row.set_active(init.threading);
        p.threads_expanded_row.set_active(init.threads_expanded);
        p.thread_newest_first_row
            .set_active(init.thread_newest_first);
        p.fold_messages_row.set_model(Some(&gtk::StringList::new(&[
            &i18n("Never"),
            &i18n("Messages already read"),
            &i18n("All but the newest"),
        ])));
        no_truncate(&p.fold_messages_row);
        p.fold_messages_row
            .set_selected(fold_messages_index(init.fold_messages));
        p.card_attachments_row.set_active(init.card_attachments);
        p.attached_messages_row.set_active(init.attached_messages);
        p.attachment_drawer_row.set_active(init.attachment_drawer);
        p.thread_expansion_row.set_active(init.thread_expansion);
        p.thread_row_newest_row.set_active(init.thread_row_newest);
        p.thread_sort_replies_row.set_active(init.thread_sort_replies);
        p.thread_senders_row.set_active(init.thread_senders);
        p.thread_tree_row.set_active(init.thread_tree);
        p.confirm_thread_delete_row
            .set_active(init.confirm_thread_delete);
        p.reply_position_row.set_model(Some(&gtk::StringList::new(&[
            &i18n("Above the messages"),
            &i18n("Below the messages"),
            &i18n("Follows the reading order"),
        ])));
        no_truncate(&p.reply_position_row);
        p.reply_position_row
            .set_selected(reply_position_index(init.reply_position));
    }

    /// Settings → Reading: the reader, its fonts and colors, and Printing.
    pub(super) fn init_reading_page(&mut self, p: &ReadingPage, init: &PrefInit) {
        no_truncate(&p.message_theme_row);
        p.read_mark_row.set_model(Some(&gtk::StringList::new(&[
            i18n("When displayed").as_str(),
            i18n("After two seconds").as_str(),
            i18n("Manually").as_str(),
        ])));
        no_truncate(&p.read_mark_row);
        p.trash_mark_read_row.set_active(init.trash_mark_read);
        p.read_mark_row
            .set_selected(read_mark_index(init.read_mark));
        p.always_show_recipients_row
            .set_active(init.always_show_recipients);
        p.pgp_labels_row.set_active(init.pgp_labels);
        p.fit_wide_row.set_active(init.fit_wide_mail);
        p.message_tabs_row.set_active(init.message_tabs);
        let find_place = &p.find_place_row;
        find_place.set_model(Some(&gtk::StringList::new(&[
            &i18n("Top of the message"),
            &i18n("Bottom of the message"),
        ])));
        find_place.set_selected(u32::from(init.reader_find_bottom));
        no_truncate(find_place);
        p.print_page_numbers_row
            .set_active(init.print_options.page_numbers);
        p.print_date_row.set_active(init.print_options.date);
        p.print_punch_margin_row
            .set_active(init.print_options.punch_margin);
        p.single_message_card_row
            .set_active(init.single_message_card);
        p.reader_switch_row.set_active(init.reader_switch);
        p.theme_switch_row.set_active(init.theme_switch);
        p.account_chip_row.set_active(init.account_chip);
        p.reader_default_row.set_model(Some(&gtk::StringList::new(&[
            &i18n("Remember the last choice"),
            &i18n("Reader View on"),
            &i18n("Reader View off"),
        ])));
        no_truncate(&p.reader_default_row);
        p.reader_default_row
            .set_selected(reader_default_index(init.reader_default));
        let zoom_labels: Vec<String> = crate::config::READER_ZOOM_STEPS
            .iter()
            .map(|z| format!("{z}%"))
            .collect();
        let zoom_labels: Vec<&str> = zoom_labels.iter().map(String::as_str).collect();
        p.reader_zoom_row
            .set_model(Some(&gtk::StringList::new(&zoom_labels)));
        no_truncate(&p.reader_zoom_row);
        super::init_rows::default_key_subtitle(
            &p.reader_zoom_row,
            crate::ui::keymap::Command::Zoom(0),
            || i18n("Ctrl+0 returns to the default."),
        );
        p.reader_zoom_row.set_selected(
            crate::config::READER_ZOOM_STEPS
                .iter()
                .position(|&z| z == init.reader_zoom)
                .unwrap_or(5) as u32,
        );
        p.previewer_pictures_row.set_active(init.previewer_pictures);
        if !crate::desktop::previewer::available() {
            let row = &p.previewer_pictures_row;
            row.set_sensitive(false);
            row.set_subtitle(&i18n("Needs Sushi, the GNOME file previewer."));
        }

        let theme_labels_owned: Vec<String> = MESSAGE_THEMES.iter().map(|(l, _)| i18n(l)).collect();
        let theme_labels: Vec<&str> = theme_labels_owned.iter().map(String::as_str).collect();
        p.message_theme_row
            .set_model(Some(&gtk::StringList::new(&theme_labels)));
        let theme_sel = MESSAGE_THEMES
            .iter()
            .position(|(_, t)| *t == init.message_theme)
            .unwrap_or(0);
        p.message_theme_row.set_selected(theme_sel as u32);
        // The reader's font override (#56): the button shows the chosen font,
        // or the interface font when none was chosen yet (so what it shows is
        // what the reader will use); the row only responds while the switch
        // is on.
        {
            let desc = if init.reader_font.trim().is_empty() {
                gtk::Settings::default()
                    .and_then(|s| s.gtk_font_name())
                    .map(|f| f.to_string())
                    .unwrap_or_else(|| "Cantarell 11".to_string())
            } else {
                init.reader_font.clone()
            };
            p.reader_font_button
                .set_font_desc(&gtk::pango::FontDescription::from_string(&desc));
            p.reader_font_row.set_sensitive(init.override_fonts);
            let font_row = p.reader_font_row.clone();
            p.override_fonts_row.connect_active_notify(move |row| {
                font_row.set_sensitive(row.is_active());
            });
        }
        p.override_fonts_row.set_active(init.override_fonts);
        p.override_colors_row.set_active(init.override_colors);
        // Plain-text messages in monospace (#181): the font button shows
        // the desktop's monospace font until another is chosen.
        {
            let desc = if init.plain_font.trim().is_empty() {
                crate::desktop::session::monospace_font()
            } else {
                init.plain_font.clone()
            };
            p.plain_font_button
                .set_font_desc(&gtk::pango::FontDescription::from_string(&desc));
            p.plain_font_row.set_sensitive(init.plain_monospace);
            let font_row = p.plain_font_row.clone();
            p.plain_mono_row.connect_active_notify(move |row| {
                font_row.set_sensitive(row.is_active());
            });
        }
        p.plain_mono_row.set_active(init.plain_monospace);
        p.prefer_plain_row.set_active(init.prefer_plain);
    }

    /// Settings → Composing, spelling included.
    pub(super) fn init_composing_page(
        &mut self,
        p: &ComposingPage,
        init: &PrefInit,
        sender: &ComponentSender<Self>,
    ) {
        p.request_receipts_row.set_active(init.request_receipts);
        no_truncate(&p.returned_receipts_row);
        p.returned_receipts_row
            .set_selected(super::choices::returned_receipts_index(
                init.returned_receipts,
            ));
        p.compose_inline_row.set_active(init.compose_inline);
        p.compose_window_above_row
            .set_active(init.compose_window_above);
        p.reply_inline_row.set_active(init.reply_inline);
        p.reply_fields_row.set_active(init.reply_fields);
        self.default_from_row = Some(p.default_from_row.clone());
        self.fill_default_from_row();
        middle_ellipsize(&p.default_from_row);
        p.paste_plain_row.set_active(init.paste_plain);
        p.return_paragraph_row.set_active(init.return_paragraph);
        // "Always collapsed" in full, not ellipsized beside the description.
        p.toolbar_row
            .set_factory(Some(&crate::ui::accounts::non_ellipsizing_factory()));
        p.toolbar_row.set_selected(u32::from(init.toolbar_expanded));
        p.compose_format_row.set_model(Some(&gtk::StringList::new(&[
            &i18n("Rich text"),
            &i18n("Markdown"),
            &i18n("HTML source"),
            &i18n("Plain text"),
        ])));
        no_truncate(&p.compose_format_row);
        p.compose_format_row
            .set_selected(compose_format_index(init.compose_format));
        compose_font_setup(&p.compose_font_row, &init.compose_font, sender.clone());
        {
            let row = &p.compose_size_row;
            let sizes = crate::ui::rich_editor::SIZES;
            let names: Vec<String> = std::iter::once(i18n("Default"))
                .chain(sizes.iter().map(|pt| pt.to_string()))
                .collect();
            row.set_model(Some(&gtk::StringList::new(
                &names.iter().map(String::as_str).collect::<Vec<_>>(),
            )));
            let at = sizes
                .iter()
                .position(|pt| *pt == init.compose_font_size)
                .map_or(0, |i| i + 1);
            row.set_selected(at as u32);
            let sender = sender.clone();
            row.connect_selected_notify(move |row| {
                let pt = row
                    .selected()
                    .checked_sub(1)
                    .and_then(|i| sizes.get(i as usize))
                    .copied()
                    .unwrap_or(0);
                let _ = sender.output(PrefOutput::SetComposeFontSize(pt));
            });
        }
        {
            // "Same as reading pane zoom" first: 0, the reader's default zoom.
            let row = &p.compose_zoom_row;
            let steps = crate::config::READER_ZOOM_STEPS;
            let names: Vec<String> = std::iter::once(i18n("Same as reading pane zoom"))
                .chain(steps.iter().map(|z| format!("{z}%")))
                .collect();
            row.set_model(Some(&gtk::StringList::new(
                &names.iter().map(String::as_str).collect::<Vec<_>>(),
            )));
            no_truncate(row);
            let at = steps
                .iter()
                .position(|z| *z == init.compose_zoom)
                .map_or(0, |i| i + 1);
            row.set_selected(at as u32);
            let sender = sender.clone();
            row.connect_selected_notify(move |row| {
                let zoom = row
                    .selected()
                    .checked_sub(1)
                    .and_then(|i| steps.get(i as usize))
                    .copied()
                    .unwrap_or(0);
                let _ = sender.output(PrefOutput::SetComposeZoom(zoom));
            });
        }
        {
            // The reader's Message appearance choices, for the editor (#746).
            let row = &p.composer_theme_row;
            let names: Vec<String> = MESSAGE_THEMES.iter().map(|(l, _)| i18n(l)).collect();
            row.set_model(Some(&gtk::StringList::new(
                &names.iter().map(String::as_str).collect::<Vec<_>>(),
            )));
            no_truncate(row);
            let at = MESSAGE_THEMES
                .iter()
                .position(|(_, t)| *t == init.composer_theme)
                .unwrap_or(0);
            row.set_selected(at as u32);
            let sender = sender.clone();
            row.connect_selected_notify(move |row| {
                let theme = MESSAGE_THEMES
                    .get(row.selected() as usize)
                    .map(|(_, t)| *t)
                    .unwrap_or_default();
                let _ = sender.output(PrefOutput::SetComposerTheme(theme));
            });
        }
        p.follow_plain_row.set_active(init.follow_plain);
        p.ask_plain_switch_row.set_active(init.ask_plain_switch);
        p.signature_position_row
            .set_model(Some(&gtk::StringList::new(&[
                &i18n("Above the quoted message"),
                &i18n("Below the quoted message"),
            ])));
        no_truncate(&p.signature_position_row);
        p.signature_position_row
            .set_selected(signature_position_index(init.signature_position));
        p.signature_dashes_row.set_active(init.signature_dashes);
        p.fold_quote_row.set_active(init.fold_quote);
        p.discard_notice_row.set_active(init.discard_notice);
        p.ask_empty_subject_row.set_active(init.ask_empty_subject);
        p.set_reply_header(&init.reply_header);
        p.set_attachment_keywords(&init.attachment_keywords);
        let undo_labels: Vec<String> = crate::config::UNDO_SEND_CHOICES
            .iter()
            .map(|&secs| match secs {
                0 => i18n("Off"),
                n => ni18n_f("{n} second", "{n} seconds", n, &[("n", &n.to_string())]),
            })
            .collect();
        let undo_labels: Vec<&str> = undo_labels.iter().map(String::as_str).collect();
        p.undo_send_row
            .set_model(Some(&gtk::StringList::new(&undo_labels)));
        no_truncate(&p.undo_send_row);
        // A delay set by hand in the file shows as the nearest one offered.
        let nearest = crate::config::UNDO_SEND_CHOICES
            .iter()
            .enumerate()
            .min_by_key(|(_, &secs)| secs.abs_diff(init.undo_send_secs))
            .map_or(0, |(i, _)| i as u32);
        p.undo_send_row.set_selected(nearest);
        p.spellcheck_row.set_active(init.spellcheck);
        // The language switches offer exactly what checking can use: the
        // installed dictionaries, behind a "System language" default. Typed
        // codes are gone — a language nobody has a dictionary for silently
        // checks nothing, so only real options are offered (#114). Any
        // number of them can be on at once (#365).
        {
            let rows = SpellLangRows::new(p.spell_lang_row.clone(), init.spellcheck_langs.clone());
            self.spell_langs = Some(rows.clone());
            // Listing the installed dictionaries reads several directories;
            // done a moment after the window is up, not before it.
            let spelling_group = p.spelling_group.clone();
            let sender = sender.clone();
            gtk::glib::idle_add_local_full(gtk::glib::Priority::LOW, move || {
                let dicts = crate::desktop::spell::installed_dictionaries();
                let system = adw::SwitchRow::builder()
                    .title(i18n("System language"))
                    .subtitle(gtk::glib::markup_escape_text(
                        &crate::desktop::spell::spell_language_names(
                            &crate::desktop::spell::system_spell_languages(),
                        ),
                    ))
                    .build();
                rows.expander.add_row(&system);
                *rows.system.borrow_mut() = Some(system.clone());
                for d in &dicts {
                    let row = adw::SwitchRow::builder()
                        .title(gtk::glib::markup_escape_text(
                            &crate::desktop::spell::language_display_name(d),
                        ))
                        .build();
                    rows.expander.add_row(&row);
                    rows.dicts.borrow_mut().push((d.clone(), row));
                }
                let current = rows.setting.borrow().clone();
                rows.show(&current);
                if dicts.is_empty() {
                    rows.expander.set_sensitive(false);
                    // A group's description is markup: "<code>" would be
                    // read as a tag and the whole line dropped.
                    spelling_group.set_description(Some(&gtk::glib::markup_escape_text(&i18n(
                        "No dictionaries found. On Flatpak, add a language with: flatpak config --set extra-languages <code>",
                    ))));
                }
                // Connected after the switches show the saved choice, and
                // guarded besides, so showing it never saves it again.
                let switches = std::iter::once((String::new(), system))
                    .chain(rows.dicts.borrow().iter().cloned())
                    .collect::<Vec<_>>();
                for (code, row) in switches {
                    let (rows, s) = (rows.clone(), sender.clone());
                    row.connect_active_notify(move |row| {
                        if let Some(next) = rows.toggled(&code, row.is_active()) {
                            let _ = s.output(PrefOutput::SetSpellcheckLangs(next));
                        }
                    });
                }
                gtk::glib::ControlFlow::Break
            });
        }
        {
            // The learned-words list manages itself entirely in widget-land:
            // the rows call the spell module directly and rebuild in place.
            let exp = p.spell_words_row.clone();
            let add = adw::EntryRow::builder().title(i18n("Add a word")).build();
            add.set_show_apply_button(true);
            {
                let exp = exp.clone();
                add.connect_apply(move |row| {
                    crate::desktop::spell::add_personal_word(&row.text());
                    row.set_text("");
                    rebuild_personal_words(&exp);
                });
            }
            exp.add_row(&add);
            rebuild_personal_words(&exp);
        }
    }
}
