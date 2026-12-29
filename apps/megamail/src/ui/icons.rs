//! Shared folder symbols for navigation, move menus and the reader.
use crate::store::FolderKind;
use gpui_kit::assets::IconName;
use gpui_kit::component::Icon;
use gpui_kit::{Hsla, IntoElement, Styled as _, px};

pub fn icon(name: IconName, size_px: f32, color: Hsla) -> impl IntoElement {
    Icon::new(name).size(px(size_px)).text_color(color)
}

pub fn folder_icon(kind: &FolderKind) -> IconName {
    match kind {
        FolderKind::Inbox => IconName::Inbox,
        FolderKind::Important => IconName::Sparkles,
        FolderKind::PaperTrail => IconName::ReceiptText,
        FolderKind::Starred => IconName::Star,
        FolderKind::Snoozed => IconName::Clock,
        FolderKind::Sent => IconName::Send,
        FolderKind::Drafts => IconName::FilePenLine,
        FolderKind::AllMail => IconName::FolderOpen,
        FolderKind::Archive => IconName::Archive,
        FolderKind::Spam => IconName::ShieldAlert,
        FolderKind::Trash => IconName::Trash,
        FolderKind::Custom(_) => IconName::Folder,
    }
}
