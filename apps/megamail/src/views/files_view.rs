//! Cross-mailbox `Files` Attachment Gallery (`Layer2`) with live search, file-type
//! category filter pills (PDFs / Images / Docs / Audio / Other), and 1-click thread jump.

use gpui_kit::assets::IconName;
use gpui_kit::component::Selectable as _;
use gpui_kit::component::input::{Input, InputEvent, InputState};
use gpui_kit::{
    AppContext as _, Context, Entity, EventEmitter, InteractiveElement as _, IntoElement,
    ParentElement as _, Render, StatefulInteractiveElement as _, Styled as _, Subscription, Window,
    div, px,
};

use crate::store::{FileCategory, FileGalleryItem, MailStore};
use crate::ui::atoms::{action_btn, empty_state, hairline_h, kit_btn, pill_tag, surface};

use crate::ui::tokens::{
    ButtonTone, RADIUS_MD, RADIUS_PILL, S2Tokens, SP_6, SP_8, SP_12, SP_16, SurfaceLayer,
    TYPE_BODY_S, TYPE_DETAIL, TYPE_TITLE_M, TYPE_TITLE_S, WEIGHT_BOLD, WEIGHT_MEDIUM,
};
use crate::views::format_bytes;

/// Events emitted by [`FilesView`] back to [`WorkspaceView`].
#[derive(Clone, Debug)]
pub enum FilesEvent {
    Close,
    OpenThread(String),
}

pub struct FilesView {
    store: Entity<MailStore>,
    search_input: Entity<InputState>,
    query: String,
    category: FileCategory,
    gallery: Vec<FileGalleryItem>,
    _subs: Vec<Subscription>,
}

impl EventEmitter<FilesEvent> for FilesView {}

impl FilesView {
    pub fn new(store: Entity<MailStore>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let search_input = cx.new(|cx| {
            InputState::new(window, cx).placeholder("Filter files by name, sender, or subject…")
        });
        let sub_in = cx.subscribe_in(
            &search_input,
            window,
            |this, input, ev: &InputEvent, _, cx| {
                if matches!(ev, InputEvent::Change) {
                    this.query = input.read(cx).value().to_string();
                    cx.notify();
                }
            },
        );
        let revision = |s: &MailStore| (s.list_version(), s.detail_version());
        let mut previous = revision(store.read(cx));
        let sub_store = cx.observe(&store, move |this, store, cx| {
            let s = store.read(cx);
            if previous != revision(s) {
                previous = revision(s);
                this.gallery = s.attachment_gallery();
            }
            cx.notify();
        });
        Self {
            gallery: store.read(cx).attachment_gallery(),
            store,
            search_input,
            query: String::new(),
            category: FileCategory::All,
            _subs: vec![sub_in, sub_store],
        }
    }
}

fn category_badge(tokens: &S2Tokens, cat: FileCategory) -> gpui_kit::Div {
    let (label, bg, fg) = match cat {
        FileCategory::Pdf => ("PDF", tokens.negative_soft, tokens.negative),
        FileCategory::Image => ("IMG", tokens.accent_soft, tokens.accent),
        FileCategory::Audio => ("AUDIO", tokens.positive_soft, tokens.positive),
        FileCategory::Doc => ("DOC", tokens.notice_soft, tokens.notice),
        _ => ("FILE", tokens.gray_100, tokens.text_secondary),
    };
    pill_tag(tokens, bg, fg, label)
}

impl Render for FilesView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let store = self.store.read(cx);
        let tokens = S2Tokens::from_prefs(window, store.prefs());
        let all_files = &self.gallery;
        let needle = self.query.trim().to_ascii_lowercase();
        let filtered: Vec<&FileGalleryItem> = all_files
            .iter()
            .filter(|f| {
                (self.category == FileCategory::All || f.category == self.category)
                    && (needle.is_empty()
                        || f.name.to_ascii_lowercase().contains(&needle)
                        || f.sender_name.to_ascii_lowercase().contains(&needle)
                        || f.sender_email.to_ascii_lowercase().contains(&needle)
                        || f.subject.to_ascii_lowercase().contains(&needle))
            })
            .collect();

        let view = cx.entity();

        let header = div()
            .w_full()
            .h(px(52.0))
            .px(px(SP_16))
            .flex()
            .flex_row()
            .items_center()
            .justify_between()
            .gap(px(SP_12))
            .child(
                div()
                    .flex()
                    .flex_row()
                    .items_center()
                    .gap(px(SP_8))
                    .child({
                        let v = view.clone();
                        action_btn(
                            "files-back",
                            &tokens,
                            ButtonTone::Quiet,
                            Some(IconName::ArrowLeft),
                            Some("Inbox"),
                            None,
                            false,
                            move |_, cx| {
                                v.update(cx, |_, cx| cx.emit(FilesEvent::Close));
                            },
                        )
                    })
                    .child(
                        div()
                            .text_size(px(TYPE_TITLE_M))
                            .font_weight(WEIGHT_BOLD)
                            .text_color(tokens.text_primary)
                            .child("Files"),
                    )
                    .child(
                        div()
                            .px(px(SP_8))
                            .py(px(2.0))
                            .rounded(px(RADIUS_PILL))
                            .bg(tokens.gray_100)
                            .text_size(px(TYPE_DETAIL))
                            .text_color(tokens.text_muted)
                            .child(format!("{} files", filtered.len())),
                    ),
            )
            .child(
                div().w(px(280.0)).child(
                    Input::new(&self.search_input)
                        .appearance(true)
                        .bordered(true),
                ),
            );

        let mut filter_bar = div()
            .w_full()
            .px(px(SP_16))
            .py(px(SP_8))
            .flex()
            .flex_row()
            .items_center()
            .gap(px(SP_6));
        for cat in FileCategory::ALL {
            let v = view.clone();
            let active = self.category == cat;
            filter_bar = filter_bar.child(
                kit_btn(
                    ("files-cat", cat as usize),
                    ButtonTone::Secondary,
                    None,
                    Some(cat.label()),
                    None,
                )
                .selected(active)
                .on_click(move |_, _, cx| {
                    v.update(cx, |this, cx| {
                        this.category = cat;
                        cx.notify();
                    });
                }),
            );
        }

        let body: gpui_kit::AnyElement = if filtered.is_empty() {
            empty_state(
                &tokens,
                IconName::Paperclip,
                "No attachments match",
                "Attachments from your loaded conversations appear here automatically.",
            )
            .into_any_element()
        } else {
            let mut list = div()
                .id("files-gallery-scroll")
                .flex_1()
                .min_h_0()
                .w_full()
                .overflow_y_scroll()
                .px(px(SP_16))
                .py(px(SP_12))
                .flex()
                .flex_col()
                .gap(px(SP_6));

            let hover_bg = tokens.hover_bg;
            for (idx, item) in filtered.iter().enumerate() {
                let tid = item.thread_id.clone();
                let v_open = view.clone();
                let sender = if item.sender_name.is_empty() {
                    item.sender_email.clone()
                } else {
                    item.sender_name.clone()
                };
                list = list.child(
                    div()
                        .id(("file-row", idx))
                        .w_full()
                        .px(px(SP_12))
                        .py(px(SP_8))
                        .rounded(px(RADIUS_MD))
                        .border_1()
                        .border_color(tokens.border)
                        .bg(tokens.surface(SurfaceLayer::Layer2))
                        .flex()
                        .flex_row()
                        .items_center()
                        .gap(px(SP_12))
                        .cursor_pointer()
                        .hover(move |s| s.bg(hover_bg))
                        .on_click(move |_, _, cx| {
                            v_open.update(cx, |_, cx| {
                                cx.emit(FilesEvent::OpenThread(tid.clone()));
                            });
                        })
                        .child(category_badge(&tokens, item.category))
                        .child(
                            div()
                                .flex_1()
                                .min_w_0()
                                .flex()
                                .flex_col()
                                .gap(px(2.0))
                                .child(
                                    div()
                                        .text_size(px(TYPE_TITLE_S))
                                        .font_weight(WEIGHT_BOLD)
                                        .text_color(tokens.text_primary)
                                        .truncate()
                                        .child(item.name.clone()),
                                )
                                .child(
                                    div()
                                        .text_size(px(TYPE_DETAIL))
                                        .text_color(tokens.text_muted)
                                        .truncate()
                                        .child(format!("{sender} · {}", item.subject)),
                                ),
                        )
                        .child(
                            div()
                                .flex_shrink_0()
                                .flex()
                                .flex_col()
                                .items_end()
                                .gap(px(2.0))
                                .child(
                                    div()
                                        .text_size(px(TYPE_BODY_S))
                                        .font_weight(WEIGHT_MEDIUM)
                                        .text_color(tokens.text_secondary)
                                        .child(format_bytes(item.size_bytes)),
                                )
                                .child(
                                    div()
                                        .text_size(px(TYPE_DETAIL))
                                        .text_color(tokens.text_muted)
                                        .child(item.date.clone()),
                                ),
                        ),
                );
            }
            list.into_any_element()
        };

        surface(&tokens, SurfaceLayer::Layer2)
            .size_full()
            .flex()
            .flex_col()
            .child(header)
            .child(hairline_h(&tokens))
            .child(filter_bar)
            .child(hairline_h(&tokens))
            .child(body)
    }
}
