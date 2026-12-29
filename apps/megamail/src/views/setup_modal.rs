//! Spectrum 2 Add Account modal (`Elevated`) for Email + App Password onboarding.

use gpui_kit::assets::IconName;
use gpui_kit::component::input::{Input, InputEvent, InputState};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    AppContext as _, Context, Entity, EventEmitter, FocusHandle, Focusable, IntoElement,
    KeyDownEvent, ParentElement as _, Render, Styled as _, Subscription, Window, div, px,
};

use crate::store::MailStore;
use crate::ui::atoms::{
    DialogAlign, DialogBodyMode, DialogConfig, DialogHeight, action_btn, dialog_shell, input_shell,
};
use crate::ui::icons;
use crate::ui::motion;
use crate::ui::tokens::{
    ButtonTone, RADIUS_MD, S2Tokens, SP_4, SP_8, SP_12, SP_16, TYPE_BODY_S, TYPE_DETAIL,
    TYPE_TITLE_M, WEIGHT_BOLD, WEIGHT_MEDIUM,
};

/// Events emitted by [`SetupModal`].
#[derive(Clone, Debug)]
pub enum SetupEvent {
    AccountAdded(String),
    Close,
}

pub struct SetupModal {
    focus_handle: FocusHandle,
    store: Entity<MailStore>,
    email_input: Entity<InputState>,
    password_input: Entity<InputState>,
    label_input: Entity<InputState>,
    error_message: Option<String>,
    _subscriptions: Vec<Subscription>,
}

impl EventEmitter<SetupEvent> for SetupModal {}

impl SetupModal {
    pub fn new(store: Entity<MailStore>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let email_input = cx
            .new(|cx| InputState::new(window, cx).placeholder("you@fastmail.com or you@gmail.com"));
        let password_input = cx.new(|cx| {
            InputState::new(window, cx)
                .placeholder("App password")
                .masked(true)
        });
        let label_input = cx.new(|cx| {
            InputState::new(window, cx).placeholder("Optional label (e.g. Work, Personal)")
        });

        email_input.update(cx, |s, cx| s.focus(window, cx));

        let sub_pw = cx.subscribe_in(
            &password_input,
            window,
            |this, _, ev: &InputEvent, _, cx| {
                if matches!(ev, InputEvent::PressEnter { .. }) {
                    this.submit(cx);
                }
            },
        );
        let sub_lbl = cx.subscribe_in(&label_input, window, |this, _, ev: &InputEvent, _, cx| {
            if matches!(ev, InputEvent::PressEnter { .. }) {
                this.submit(cx);
            }
        });

        Self {
            focus_handle: cx.focus_handle(),
            store,
            email_input,
            password_input,
            label_input,
            error_message: None,
            _subscriptions: vec![sub_pw, sub_lbl],
        }
    }

    fn submit(&mut self, cx: &mut Context<Self>) {
        let email = self.email_input.read(cx).value().trim().to_owned();
        let password = self.password_input.read(cx).value().trim().to_owned();
        let label_raw = self.label_input.read(cx).value().trim().to_owned();
        let label = (!label_raw.is_empty()).then_some(label_raw);

        if email.is_empty() || !email.contains('@') {
            self.error_message = Some("Enter a valid email address.".into());
            cx.notify();
            return;
        }
        if password.is_empty() {
            self.error_message = Some("Enter your IMAP/SMTP app password.".into());
            cx.notify();
            return;
        }

        let result = self.store.update(cx, |s, cx| {
            let res = s.add_account_app_password(email, password, label);
            if res.is_ok() {
                cx.notify();
            }
            res
        });

        match result {
            Ok(msg) => {
                self.error_message = None;
                cx.emit(SetupEvent::AccountAdded(msg));
            }
            Err(err) => {
                self.error_message = Some(err);
                cx.notify();
            }
        }
    }

    fn on_key_down(&mut self, ev: &KeyDownEvent, _window: &mut Window, cx: &mut Context<Self>) {
        if ev.keystroke.key == "escape" {
            cx.emit(SetupEvent::Close);
        }
    }
}

impl Focusable for SetupModal {
    fn focus_handle(&self, _cx: &gpui_kit::App) -> FocusHandle {
        self.focus_handle.clone()
    }
}

fn labeled_field(tokens: &S2Tokens, label: &str, input: Input) -> gpui_kit::Div {
    div()
        .w_full()
        .flex()
        .flex_col()
        .gap(px(SP_4))
        .child(
            div()
                .text_size(px(tokens.text(TYPE_DETAIL)))
                .font_weight(WEIGHT_MEDIUM)
                .text_color(tokens.text_secondary)
                .child(label.to_owned()),
        )
        .child(
            input_shell(tokens, input)
                .w_full()
                .min_w_0()
                .border_color(tokens.border_strong),
        )
}

impl Render for SetupModal {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let prefs = self.store.read(cx).prefs();
        let tokens = S2Tokens::from_prefs(window, prefs);
        let reduced = motion::prefers_reduced(prefs.reduced_motion, cx);
        let modal = cx.entity();

        let header = div()
            .w_full()
            .h(px(48.0))
            .px(px(SP_16))
            .flex()
            .flex_row()
            .items_center()
            .justify_between()
            .child(
                div()
                    .flex()
                    .flex_row()
                    .items_center()
                    .gap(px(SP_8))
                    .child(icons::icon(IconName::User, 16.0, tokens.text_primary))
                    .child(
                        div()
                            .text_size(px(tokens.text(TYPE_TITLE_M)))
                            .font_weight(WEIGHT_BOLD)
                            .text_color(tokens.text_primary)
                            .child("Add Email Account"),
                    ),
            )
            .child({
                let m = modal.clone();
                action_btn(
                    "setup-close",
                    &tokens,
                    ButtonTone::Quiet,
                    Some(IconName::Close),
                    None,
                    Some("Esc"),
                    false,
                    move |_, cx| m.update(cx, |_, cx| cx.emit(SetupEvent::Close)),
                )
            });

        let body = div()
            .w_full()
            .p(px(SP_16))
            .flex()
            .flex_col()
            .gap(px(SP_12))
            .child(
                div()
                    .text_size(px(tokens.text(TYPE_DETAIL)))
                    .text_color(tokens.text_muted)
                    .child("MegaMail automatically discovers encrypted IMAP/SMTP settings for Fastmail, Gmail, iCloud, and custom domains."),
            )
            .child(labeled_field(
                &tokens,
                "Email address",
                Input::new(&self.email_input).appearance(false).bordered(false),
            ))
            .child(labeled_field(
                &tokens,
                "App password",
                Input::new(&self.password_input)
                    .appearance(false)
                    .bordered(false)
                    .mask_toggle(),
            ))
            .child(labeled_field(
                &tokens,
                "Account label (optional)",
                Input::new(&self.label_input).appearance(false).bordered(false),
            ))
            .when_some(self.error_message.as_ref(), |el, err| {
                el.child(
                    div()
                        .w_full()
                        .px(px(SP_12))
                        .py(px(SP_8))
                        .rounded(px(RADIUS_MD))
                        .bg(tokens.negative_soft)
                        .text_color(tokens.negative)
                        .text_size(px(tokens.text(TYPE_BODY_S)))
                        .child(err.clone()),
                )
            });

        let footer = div()
            .w_full()
            .px(px(SP_16))
            .py(px(SP_12))
            .flex()
            .flex_row()
            .items_center()
            .justify_end()
            .gap(px(SP_8))
            .child({
                let m = modal.clone();
                action_btn(
                    "setup-cancel",
                    &tokens,
                    ButtonTone::Quiet,
                    None,
                    Some("Cancel"),
                    None,
                    false,
                    move |_, cx| m.update(cx, |_, cx| cx.emit(SetupEvent::Close)),
                )
            })
            .child({
                let m = modal;
                action_btn(
                    "setup-submit",
                    &tokens,
                    ButtonTone::Accent,
                    Some(IconName::Check),
                    Some("Connect Account"),
                    None,
                    false,
                    move |_, cx| m.update(cx, |this, cx| this.submit(cx)),
                )
            })
            .into_any_element();

        dialog_shell(
            &tokens,
            window,
            &self.focus_handle,
            DialogConfig {
                id: "setup-modal",
                max_w: 460.0,
                max_h: 640.0,
                align: DialogAlign::Center,
                height: DialogHeight::Intrinsic,
                body_mode: DialogBodyMode::Scroll,
                reduced_motion: reduced,
            },
            header,
            body,
            Some(footer),
            cx.listener(Self::on_key_down),
            cx.listener(|_, _, _, cx| cx.emit(SetupEvent::Close)),
        )
    }
}
