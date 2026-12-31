//! The child components: their launch, and their outputs turned into the
//! messages they mean to the root component.

use adw::prelude::*;
use relm4::prelude::*;

use crate::config;
use crate::models::FolderKind;
use crate::ui::attachment_drawer::AttachmentDrawer;
use crate::ui::attachments_gallery::{AttachmentsGallery, GalleryOutput};
use crate::ui::contacts_page::{ContactsPage, ContactsPageOutput};
use crate::ui::message_list::{MessageList, MessageListOutput};
use crate::ui::message_view::{MessageView, MessageViewOutput};
use crate::ui::notifications::{NotificationCenter, NotifyOutput};
use crate::ui::preferences::PrefOutput;
use crate::ui::reader_swap::ReaderSwap;
use crate::ui::sidebar::{Sidebar, SidebarOutput};

use super::attachments::AttachmentTarget;
use super::boot::{sidebar_init, start_target, Boot};
use super::model::AppModel;
use super::msg::AppMsg;
use super::types::UnifiedView;

/// What the message list reports, as the message it means here.
fn message_list_output_msg(out: MessageListOutput) -> AppMsg {
    match out {
        MessageListOutput::Selected {
            message,
            thread,
            solo,
            ahead,
        } => AppMsg::MessageSelected {
            message,
            thread,
            solo,
            ahead,
        },
        MessageListOutput::SelectionKeys(keys) => AppMsg::SelectionKeys(keys),
        MessageListOutput::Checked(count) => AppMsg::ListChecked(count),
        MessageListOutput::ViewMissed => AppMsg::EmitUnifiedNow,
        MessageListOutput::Tapped => AppMsg::PhonePage { reading: true },
        MessageListOutput::FoldedDays(keys) => AppMsg::ListFoldedDays(keys),
        MessageListOutput::MoveMessages {
            account_id,
            dest,
            messages,
        } => AppMsg::MoveMessagesTo {
            account_id,
            dest,
            messages,
        },
        MessageListOutput::DeleteThread { messages } => AppMsg::DeleteThread(messages),
        MessageListOutput::ThreadGrew { message, thread } => AppMsg::ThreadGrew {
            message: Box::new(message),
            thread,
        },
        MessageListOutput::ThreadsListed { groups } => AppMsg::ThreadsListed { groups },
        MessageListOutput::CountChanged(text) => AppMsg::ListCount(text),
        MessageListOutput::Activated { message, thread } => {
            AppMsg::OpenMessageWindow { message, thread }
        }
        MessageListOutput::CardMenuClosed => AppMsg::Holo(super::holo::HoloMsg::MenuClosed),
        MessageListOutput::Action {
            action,
            message,
            conversation,
        } => AppMsg::RowAction {
            action,
            message,
            conversation,
        },
        MessageListOutput::SetTag {
            message,
            keyword,
            add,
        } => AppMsg::SetTag {
            message,
            keyword,
            add,
        },
        MessageListOutput::SetTagMany {
            messages,
            keyword,
            add,
        } => AppMsg::SetTagMany {
            messages,
            keyword,
            add,
        },
        MessageListOutput::Bulk { action, messages } => AppMsg::Bulk { action, messages },
        MessageListOutput::Snooze { messages, choice } => {
            AppMsg::SnoozeMessages { messages, choice }
        }
        MessageListOutput::MoveTo {
            messages,
            offer_whole,
            x,
            y,
        } => AppMsg::ListMoveTo {
            messages,
            offer_whole,
            x,
            y,
        },
        MessageListOutput::CopyTo {
            messages,
            offer_whole,
            x,
            y,
        } => AppMsg::ListCopyTo {
            messages,
            offer_whole,
            x,
            y,
        },
        MessageListOutput::SelectionCleared => AppMsg::ClearReader,
        MessageListOutput::OpenedByKey { already_open } => AppMsg::OpenedByKey { already_open },
        MessageListOutput::SearchActive(active) => AppMsg::SearchActive(active),
        MessageListOutput::FindInBodies { terms } => AppMsg::FindInBodies { terms },
        MessageListOutput::FindOnServers { terms, scope } => AppMsg::FindOnServers { terms, scope },
        MessageListOutput::SortChanged(key, reversed) => AppMsg::ListSortChanged(key, reversed),
        MessageListOutput::ColumnWidths(widths) => AppMsg::ListColumnWidths(widths),
        MessageListOutput::CustomizeColumns => AppMsg::CustomizeColumns,
    }
}

/// What the message view reports, as the message it means here.
fn message_view_output_msg(out: MessageViewOutput) -> AppMsg {
    match out {
        MessageViewOutput::AllowSender(addr) => AppMsg::AllowSender(addr),
        MessageViewOutput::SetRemote {
            account_id,
            id,
            show,
        } => AppMsg::SetRemoteContent {
            account_id,
            id,
            show,
        },
        MessageViewOutput::ShowImage(att) => AppMsg::ShowLightbox {
            items: vec![att],
            start: 0,
        },
        MessageViewOutput::OpenWindow(m) => AppMsg::OpenMessageWindow {
            message: *m,
            thread: Vec::new(),
        },
        MessageViewOutput::SheetMenu(x, y) => AppMsg::Holo(super::holo::HoloMsg::SheetMenu(x, y)),
        MessageViewOutput::SheetAct(item) => AppMsg::Holo(super::holo::HoloMsg::Act(item)),
        MessageViewOutput::CardAction { action, message } => AppMsg::CardAction { action, message },
        MessageViewOutput::AttachmentAction {
            account_id,
            id,
            index,
            inner,
            action,
        } => AppMsg::CardAttachment {
            account_id,
            id,
            index,
            inner,
            action,
        },
        MessageViewOutput::CardMenu { message, x, y, hit } => AppMsg::CardMenu {
            message,
            x,
            y,
            hit,
            popout: None,
        },
        MessageViewOutput::PlainText { message, entry } => AppMsg::PlainText { message, entry },
        MessageViewOutput::MarkSeen { account_id, id } => {
            AppMsg::ThreadMessageSeen { account_id, id }
        }
        MessageViewOutput::SelectCards(keys) => AppMsg::SelectCards(keys),
        MessageViewOutput::ComposeTo(addr) => AppMsg::ComposeTo(addr),
        MessageViewOutput::AddContactAddr(addr) => AppMsg::AddContactAddr(addr),
        MessageViewOutput::ReloadBody(m) => AppMsg::ReloadBody(m),
        MessageViewOutput::Notice(text) => AppMsg::Notice(text),
        MessageViewOutput::ReaderMode(on) => AppMsg::SetReaderMode(on),
        MessageViewOutput::Zoom(step) => AppMsg::ZoomMessage(step),
        MessageViewOutput::Unsubscribe { message, info } => AppMsg::Unsubscribe { message, info },
        MessageViewOutput::ReceiptAnswer { message, send } => {
            AppMsg::ReceiptAnswer { message, send }
        }
        MessageViewOutput::InviteAction {
            message,
            invite,
            action,
        } => AppMsg::InviteAction {
            message,
            invite,
            action,
        },
    }
}

/// What the attachment drawer reports, as the message it means here.
fn attachment_drawer_output_msg(out: crate::ui::attachment_drawer::DrawerOutput) -> AppMsg {
    match out {
        crate::ui::attachment_drawer::DrawerOutput::ShowLightbox { items, start } => {
            AppMsg::ShowLightbox { items, start }
        }
        crate::ui::attachment_drawer::DrawerOutput::ShowInMessage(att) => {
            AppMsg::ShowAttachmentInMessage(att)
        }
        crate::ui::attachment_drawer::DrawerOutput::DeleteFromServer(att) => {
            AppMsg::DeleteDrawerAttachment(att)
        }
    }
}

/// What the gallery reports, as the message it means here.
fn gallery_output_msg(out: GalleryOutput) -> AppMsg {
    match out {
        GalleryOutput::Restaged => AppMsg::Holo(super::holo::HoloMsg::Look),
        GalleryOutput::OpenMessage {
            account_id,
            folder_path,
            uid,
        } => AppMsg::OpenAttachmentMessage {
            account_id,
            folder_path,
            uid,
        },
        GalleryOutput::Load(req) => AppMsg::GalleryLoad(Box::new(req)),
        GalleryOutput::Fetch {
            account_id,
            folder_path,
            uid,
        } => AppMsg::GalleryFetch {
            account_id,
            folder_path,
            uid,
        },
        GalleryOutput::Previews { account_id, folder_path, uids } => AppMsg::GalleryPreviews { account_id, folder_path, uids },
        GalleryOutput::DeleteFromServer {
            account_id,
            folder_path,
            uid,
            name,
            size,
        } => AppMsg::AskDeleteAttachment(AttachmentTarget {
            account_id,
            message_id: uid,
            path: folder_path,
            uid,
            name,
            size,
        }),
    }
}

/// What the contacts page reports, as the message it means here.
fn contacts_page_output_msg(out: ContactsPageOutput) -> AppMsg {
    match out {
        ContactsPageOutput::Restaged => AppMsg::Holo(super::holo::HoloMsg::Look),
        ContactsPageOutput::Compose(email) => AppMsg::ComposeTo(email),
        ContactsPageOutput::ComposeBcc(field) => AppMsg::ComposeBcc(field),
        ContactsPageOutput::ToggleSidebar => AppMsg::ToggleSidebar,
        ContactsPageOutput::SidebarButtonRest(w) => AppMsg::SidebarButtonRest(w),
        ContactsPageOutput::SaveContact { book_uid, vcard } => {
            AppMsg::SaveContact { book_uid, vcard }
        }
        ContactsPageOutput::CreateContact { book_uid, vcard } => {
            AppMsg::CreateContact { book_uid, vcard }
        }
        ContactsPageOutput::SaveGroup {
            book_uid,
            format,
            original,
            edit,
        } => AppMsg::SaveGroup {
            book_uid,
            format,
            original,
            edit,
        },
        ContactsPageOutput::DeleteContacts(keys) => AppMsg::DeleteContacts(keys),
        ContactsPageOutput::MoveGroup {
            from,
            uid,
            to,
            format,
            edit,
        } => AppMsg::MoveGroup {
            from,
            uid,
            to,
            format,
            edit,
        },
        ContactsPageOutput::MoveContacts { to, cards } => AppMsg::MoveContacts { to, cards },
        ContactsPageOutput::CopyContacts { to, cards } => AppMsg::CopyContacts { to, cards },
        ContactsPageOutput::RenameBook { uid, name } => AppMsg::RenameBook { uid, name },
        ContactsPageOutput::Tree(tree) => AppMsg::ContactTree(tree),
        ContactsPageOutput::ImportContacts { paths, book } => {
            AppMsg::ImportContacts { paths, book }
        }
        ContactsPageOutput::ImportThunderbird { book } => AppMsg::ImportThunderbird { book },
        ContactsPageOutput::ImportFromMail { book } => AppMsg::ImportFromMail { book },
        ContactsPageOutput::WantSuggestions => AppMsg::ContactSuggestions,
        ContactsPageOutput::ShowPhoto { name, data } => {
            // The lightbox routes by extension — a bare contact
            // name sent the JPEG down the PDF path, where poppler
            // hung the UI trying to parse it. Name it by content.
            let name = format!("{name}.{}", crate::models::image_ext(&data));
            AppMsg::ShowLightbox {
                items: vec![crate::models::Attachment {
                    name,
                    data: data.into(),
                }],
                start: 0,
            }
        }
    }
}

/// What the notifications reports, as the message it means here.
fn notifications_output_msg(out: NotifyOutput) -> AppMsg {
    match out {
        NotifyOutput::CountChanged(n) => AppMsg::NotifyCount(n),
        NotifyOutput::ExportLog => AppMsg::Pref(PrefOutput::ExportLog),
        NotifyOutput::Shown(shown) => AppMsg::StatusBarShown(shown),
    }
}

/// Route a sidebar instance's output to the app — the docked rail and the
/// floating peek panel are two instances, driven alike.
pub(super) fn sidebar_output_msg(out: SidebarOutput) -> AppMsg {
    match out {
        SidebarOutput::UnifiedSelected => {
            AppMsg::UnifiedSelected(UnifiedView::Kind(FolderKind::Inbox))
        }
        SidebarOutput::StandIn => AppMsg::StandInView,
        SidebarOutput::UnifiedKindSelected(kind) => {
            AppMsg::UnifiedSelected(UnifiedView::Kind(kind))
        }
        SidebarOutput::AccountStarredSelected { account_id, own_row } => {
            AppMsg::AccountStarredSelected { account_id, own_row }
        }
        SidebarOutput::UnifiedFilteredSelected => AppMsg::UnifiedSelected(UnifiedView::Filtered),
        SidebarOutput::UnifiedFavoritesSelected => AppMsg::UnifiedSelected(UnifiedView::Favorites),
        SidebarOutput::UnifiedTagsSelected => AppMsg::TagSelected {
            keyword: None,
            account: None,
        },
        SidebarOutput::SmartSelected(id) => AppMsg::SmartSelected(id),
        SidebarOutput::TagSelected { keyword, account } => AppMsg::TagSelected {
            keyword: Some(keyword),
            account,
        },
        SidebarOutput::ToggleAccountTags(id) => AppMsg::ToggleAccountTags(id),
        SidebarOutput::AttachmentsSelected => AppMsg::ShowAttachments,
        SidebarOutput::CalendarSelected => AppMsg::ShowCalendar,
        SidebarOutput::ContactsClicked => AppMsg::OpenContacts,
        SidebarOutput::RefreshRequested => AppMsg::Refresh,
        SidebarOutput::HoloSlowly => AppMsg::Holo(super::holo::HoloMsg::Slowly),
        SidebarOutput::StatusBarRequested => AppMsg::ToggleNotifications,
        SidebarOutput::SettingsPage(page) => AppMsg::ShowSettingsPage(page.id().into()),
        SidebarOutput::OpenGnomeContacts => AppMsg::LaunchGnomeContacts,
        SidebarOutput::ContactScope(scope) => AppMsg::ContactScope(scope),
        SidebarOutput::ContactDrop { keys, on, moving } => AppMsg::ContactDrop { keys, on, moving },
        SidebarOutput::ContactTreeAction(action) => AppMsg::ContactTreeAction(action),
        SidebarOutput::ContactsFolded(keys) => AppMsg::ContactsFolded(keys),
        SidebarOutput::OutboxSelected => AppMsg::ShowOutbox,
        SidebarOutput::FolderSelected {
            account_id,
            folder_id,
            name,
            path,
        } => AppMsg::FolderSelected {
            account_id,
            folder_id,
            name,
            path,
        },
        SidebarOutput::PointerPicked => AppMsg::ReclaimListFocus,
        SidebarOutput::AccountFolded { id, folded } => AppMsg::AccountFolded { id, folded },
        SidebarOutput::ToggleCustomFolders(id) => AppMsg::ToggleCustomFolders(id),
        SidebarOutput::CollapsedChanged(collapsed) => AppMsg::SidebarCollapsed(collapsed),
        SidebarOutput::SectionsOpen {
            all_inboxes,
            filtered,
            tags,
            starred,
            sent,
            drafts,
            archive,
            junk,
            trash,
            snoozed,
            favorites,
            smart,
            contacts,
        } => AppMsg::SidebarSectionsOpen {
            all_inboxes,
            filtered,
            tags,
            starred,
            sent,
            drafts,
            archive,
            junk,
            trash,
            snoozed,
            favorites,
            smart,
            contacts,
        },
        SidebarOutput::FolderNodeCollapsed {
            account_id,
            path,
            collapsed,
        } => AppMsg::FolderNodeCollapsed {
            account_id,
            path,
            collapsed,
        },
        SidebarOutput::AddAccount => AppMsg::AddFirstAccount,
        SidebarOutput::ComposeRequested => AppMsg::Compose,
        SidebarOutput::ComposeFromTemplateRequested => AppMsg::NewFromTemplate,
        SidebarOutput::Context(action) => AppMsg::SidebarContext(action),
        SidebarOutput::MoveMessages {
            dest_account,
            dest,
            items,
        } => AppMsg::DropMoveMessages {
            dest_account,
            dest,
            items,
        },
        SidebarOutput::MoveFolder {
            account_id,
            path,
            dest,
        } => AppMsg::MoveFolder {
            account_id,
            path,
            dest,
        },
        SidebarOutput::ReorderFolders { account_id, paths } => {
            AppMsg::ReorderFolders { account_id, paths }
        }
        SidebarOutput::PlaceFolder {
            account_id,
            path,
            dest,
            target,
            after,
        } => AppMsg::PlaceFolder {
            account_id,
            path,
            dest,
            target,
            after,
        },
        SidebarOutput::SetFolderSort { account_id, sort } => {
            AppMsg::SetAccountFolderSort { account_id, sort }
        }
    }
}

/// The child components, launched before the model that owns them.
pub(super) struct Children {
    pub(super) sidebar: Controller<Sidebar>,
    pub(super) peek_sidebar: Controller<Sidebar>,
    pub(super) message_list: Controller<MessageList>,
    pub(super) message_view: Controller<MessageView>,
    pub(super) attachment_drawer: Controller<AttachmentDrawer>,
    pub(super) reader_swap: ReaderSwap,
    pub(super) lightbox: Controller<crate::ui::lightbox::Lightbox>,
    pub(super) gallery: Controller<AttachmentsGallery>,
    pub(super) contacts_compose_revealer: gtk::Revealer,
    pub(super) contacts_page: Controller<ContactsPage>,
    pub(super) calendar_page: Controller<crate::ui::calendar_page::CalendarPage>,
    pub(super) task_panel: Controller<crate::ui::task_panel::TaskPanel>,
    pub(super) notifications: Controller<NotificationCenter>,
}

impl Children {
    /// Launches every child with its output forwarded to the root.
    pub(super) fn launch(boot: &Boot, sender: &ComponentSender<AppModel>) -> Self {
        let show_attachments = boot.prefs.show_attachments;
        let start = start_target(boot.prefs.start_view, &boot.config);
        let sidebar = Sidebar::builder()
            .launch(sidebar_init(
                &boot.sidebar_state,
                show_attachments,
                boot.rail_now,
                false,
                start,
                super::uri_queue::opening_view(boot.prefs.contacts_enabled),
            ))
            .forward(sender.input_sender(), sidebar_output_msg);
        // The peek panel's rows: a second, always-expanded instance.
        let peek_sidebar = Sidebar::builder()
            .launch(sidebar_init(
                &boot.sidebar_state,
                show_attachments,
                false,
                true,
                None,
                None,
            ))
            .forward(sender.input_sender(), sidebar_output_msg);

        let message_list = MessageList::builder()
            .launch(())
            .forward(sender.input_sender(), message_list_output_msg);

        // Opening a message freezes the reader and its drawer as one pane.
        let reader_swap = ReaderSwap::new();
        let message_view = MessageView::builder()
            .launch(reader_swap.clone())
            .forward(sender.input_sender(), message_view_output_msg);

        // The drawer owns a Paned whose top pane is the reader body, so hand it
        // the message-view widget to dock beneath.
        let attachment_drawer = AttachmentDrawer::builder()
            .launch(crate::ui::attachment_drawer::DrawerInit {
                state: config::load_drawer_state(),
                reader: message_view.widget().clone().upcast(),
            })
            .forward(sender.input_sender(), attachment_drawer_output_msg);
        reader_swap.set_pane(attachment_drawer.widget());

        let lightbox = crate::ui::lightbox::Lightbox::builder().launch(()).detach();

        let gallery = AttachmentsGallery::builder()
            .launch(())
            .forward(sender.input_sender(), gallery_output_msg);

        // Built here (not in the model literal) because the contacts page
        // mounts it over its detail pane at launch.
        let contacts_compose_revealer = {
            let r = crate::ui::cover_slot::new();
            r.set_can_target(false);
            r
        };
        let contacts_page = ContactsPage::builder()
            .launch(contacts_compose_revealer.clone())
            .forward(sender.input_sender(), contacts_page_output_msg);

        let calendar_page = crate::ui::calendar_page::CalendarPage::builder()
            .launch(super::calendar::calendar_init(&boot.config))
            .forward(sender.input_sender(), AppMsg::Calendar);
        let task_panel = crate::ui::task_panel::TaskPanel::builder()
            .launch(())
            .forward(sender.input_sender(), AppMsg::Tasks);
        // Each sidebar has its own copy of the Calendars list, for beside
        // the account rail.
        for sb in [&sidebar, &peek_sidebar] {
            let (list, foot) = calendar_page.model().sidebar_calendars();
            sb.state().get_mut().model.set_calendar_panel(list, foot);
        }
        // The modules' searches, and the gallery's controls, are one set of
        // widgets lent to both sidebars: the one on screen shows them, the
        // docked sidebar's, or the peek panel while it is open over the
        // rail (see `AppModel::sync_module_holder`).
        for sb in [&sidebar, &peek_sidebar] {
            use crate::ui::sidebar::Sel;
            let mut state = sb.state().get_mut();
            let search = calendar_page.model().sidebar_search();
            state.model.set_module_search(Sel::Calendar, search);
            let search = contacts_page.model().sidebar_search();
            state.model.set_module_search(Sel::Contacts, search);
            let (search, list, foot) = gallery.model().sidebar_panel();
            state.model.set_attachments_panel(list, foot);
            state.model.set_module_search(Sel::Attachments, search);
        }

        let notifications = NotificationCenter::builder()
            .launch(())
            .forward(sender.input_sender(), notifications_output_msg);
        Children {
            sidebar,
            peek_sidebar,
            message_list,
            message_view,
            attachment_drawer,
            reader_swap,
            lightbox,
            gallery,
            contacts_compose_revealer,
            contacts_page,
            calendar_page,
            task_panel,
            notifications,
        }
    }
}
