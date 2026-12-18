//! Settings → Conversations: threading in the list, how a conversation
//! unfolds in the reading pane, and its attachments.

use adw::prelude::*;

use super::super::{PrefInput, PrefOutput, Preferences, ViewSender};
use crate::i18n::i18n;

/// The page, and the rows on it that the window reaches later.
#[derive(Debug)]
pub(in crate::ui::preferences) struct ConversationsPage {
    pub(in crate::ui::preferences) page: adw::PreferencesPage,
    pub(in crate::ui::preferences) threading_row: adw::SwitchRow,
    pub(in crate::ui::preferences) thread_expansion_row: adw::SwitchRow,
    pub(in crate::ui::preferences) threads_expanded_row: adw::SwitchRow,
    pub(in crate::ui::preferences) thread_newest_first_row: adw::SwitchRow,
    pub(in crate::ui::preferences) fold_messages_row: adw::ComboRow,
    pub(in crate::ui::preferences) thread_row_newest_row: adw::SwitchRow,
    pub(in crate::ui::preferences) thread_sort_replies_row: adw::SwitchRow,
    pub(in crate::ui::preferences) thread_senders_row: adw::SwitchRow,
    pub(in crate::ui::preferences) thread_tree_row: adw::SwitchRow,
    pub(in crate::ui::preferences) reply_position_row: adw::ComboRow,
    pub(in crate::ui::preferences) card_attachments_row: adw::SwitchRow,
    pub(in crate::ui::preferences) attached_messages_row: adw::SwitchRow,
    pub(in crate::ui::preferences) attachment_drawer_row: adw::SwitchRow,
    pub(in crate::ui::preferences) confirm_thread_delete_row: adw::SwitchRow,
}

impl ConversationsPage {
    pub(in crate::ui::preferences) fn build(model: &Preferences, sender: &ViewSender) -> Self {
        relm4::view! {
            page = adw::PreferencesPage {
                add = &adw::PreferencesGroup {
                    set_title: &i18n("Message List"),

                    #[name = "threading_row"]
                    adw::SwitchRow {
                        set_title: &i18n("Group messages by conversation"),
                        connect_active_notify[sender] => move |row| {
                            sender.input(PrefInput::ToggleThreading(row.is_active()));
                        },
                    },

                    #[name = "thread_expansion_row"]
                    adw::SwitchRow {
                        // Kept current by update_view.
                        set_sensitive: model.threading,
                        set_title: &i18n("Expandable conversations"),
                        set_subtitle: &i18n("Off, a conversation’s messages show only in the reading pane."),
                        connect_active_notify[sender] => move |row| {
                            sender.input(PrefInput::ToggleThreadExpansion(row.is_active()));
                        },
                    },

                    #[name = "threads_expanded_row"]
                    adw::SwitchRow {
                        // Kept current by update_view.
                        set_sensitive: model.threading && model.thread_expansion,
                        set_title: &i18n("Expand conversations by default"),
                        connect_active_notify[sender] => move |row| {
                            let _ = sender.output(PrefOutput::SetThreadsExpanded(row.is_active()));
                        },
                    },

                    // A reply tree needs rows to put the replies in (#820).
                    #[name = "thread_tree_row"]
                    adw::SwitchRow {
                        // Kept current by update_view.
                        set_sensitive: model.threading && model.thread_expansion,
                        set_title: &i18n("Show replies as a tree"),
                        set_subtitle: &i18n("In the one-line list, under the message each one answers."),
                        connect_active_notify[sender] => move |row| {
                            let _ = sender.output(PrefOutput::SetThreadTree(row.is_active()));
                        },
                    },

                    #[name = "thread_row_newest_row"]
                    adw::SwitchRow {
                        // Kept current by update_view.
                        set_sensitive: model.threading,
                        set_title: &i18n("Show your own replies in the message list"),
                        set_subtitle: &i18n("Off shows the last message that arrived."),
                        connect_active_notify[sender] => move |row| {
                            let _ = sender.output(PrefOutput::SetThreadRowNewest(row.is_active()));
                        },
                    },

                    // Placed by a time the row would not show is out of
                    // place, so it waits on the row above (#809).
                    #[name = "thread_sort_replies_row"]
                    adw::SwitchRow {
                        // Kept current by update_view and the row above.
                        set_sensitive: false,
                        set_title: &i18n("Move conversations up when you reply"),
                        set_subtitle: &i18n("Only when sorted newest first."),
                        connect_active_notify[sender] => move |row| {
                            let _ = sender.output(PrefOutput::SetThreadSortReplies(row.is_active()));
                        },
                    },

                    #[name = "thread_senders_row"]
                    adw::SwitchRow {
                        // Kept current by update_view.
                        set_sensitive: model.threading,
                        set_title: &i18n("Show all senders"),
                        set_subtitle: &i18n("Off shows only who wrote last."),
                        connect_active_notify[sender] => move |row| {
                            let _ = sender.output(PrefOutput::SetThreadSenders(row.is_active()));
                        },
                    },

                    #[name = "confirm_thread_delete_row"]
                    adw::SwitchRow {
                        set_title: &i18n("Confirm conversation deletion"),
                        connect_active_notify[sender] => move |row| {
                            let _ = sender.output(PrefOutput::SetConfirmThreadDelete(row.is_active()));
                        },
                    },
                },

                add = &adw::PreferencesGroup {
                    set_title: &i18n("Reading Pane"),

                    #[name = "thread_newest_first_row"]
                    adw::SwitchRow {
                        set_title: &i18n("Newest message first"),
                        set_subtitle: &i18n("In the reading pane."),
                        connect_active_notify[sender] => move |row| {
                            let _ = sender.output(PrefOutput::SetThreadNewestFirst(row.is_active()));
                        },
                    },

                    #[name = "fold_messages_row"]
                    adw::ComboRow {
                        set_title: &i18n("Fold earlier messages"),
                        set_subtitle: &i18n("The newest always opens."),
                        connect_selected_notify[sender] => move |row| {
                            sender.input(PrefInput::ChangeFoldMessages(row.selected()));
                        },
                    },

                    #[name = "reply_position_row"]
                    adw::ComboRow {
                        set_title: &i18n("Reply editor position"),
                        set_subtitle: &i18n("Following the reading order puts it where the conversation ends."),
                        connect_selected_notify[sender] => move |row| {
                            sender.input(PrefInput::ChangeReplyPosition(row.selected()));
                        },
                    },
                },

                add = &adw::PreferencesGroup {
                    set_title: &i18n("Attachments"),

                    #[name = "card_attachments_row"]
                    adw::SwitchRow {
                        set_title: &i18n("Attachments on each message"),
                        connect_active_notify[sender] => move |row| {
                            let _ = sender.output(PrefOutput::SetCardAttachments(row.is_active()));
                        },
                    },

                    #[name = "attached_messages_row"]
                    adw::SwitchRow {
                        set_title: &i18n("Show attached messages in full"),
                        set_subtitle: &i18n("Below the message they came with."),
                        connect_active_notify[sender] => move |row| {
                            let _ = sender.output(PrefOutput::SetAttachedMessages(row.is_active()));
                        },
                    },

                    #[name = "attachment_drawer_row"]
                    adw::SwitchRow {
                        set_title: &i18n("Attachment drawer"),
                        connect_active_notify[sender] => move |row| {
                            let _ = sender.output(PrefOutput::SetAttachmentDrawer(row.is_active()));
                        },
                    },
                },
            }
        }
        // The row above answers straight to the app, so the page's model
        // never hears of it: follow it here.
        {
            let follower = thread_sort_replies_row.clone();
            let threading = threading_row.clone();
            thread_row_newest_row.connect_active_notify(move |row| {
                follower.set_sensitive(threading.is_active() && row.is_active());
            });
        }
        Self {
            page,
            threading_row,
            thread_expansion_row,
            threads_expanded_row,
            thread_newest_first_row,
            fold_messages_row,
            thread_row_newest_row,
            thread_sort_replies_row,
            thread_senders_row,
            thread_tree_row,
            reply_position_row,
            card_attachments_row,
            attached_messages_row,
            attachment_drawer_row,
            confirm_thread_delete_row,
        }
    }

    /// The view's `#[watch]` setters for this page, in the order the
    /// view had them (see the module comment of `pages`).
    pub(in crate::ui::preferences) fn update_view(&self, model: &Preferences) {
        self.thread_expansion_row.set_sensitive(model.threading);
        self.threads_expanded_row
            .set_sensitive(model.threading && model.thread_expansion);
        self.thread_tree_row
            .set_sensitive(model.threading && model.thread_expansion);
        self.thread_row_newest_row.set_sensitive(model.threading);
        self.thread_sort_replies_row
            .set_sensitive(model.threading && self.thread_row_newest_row.is_active());
        self.thread_senders_row.set_sensitive(model.threading);
    }
}
