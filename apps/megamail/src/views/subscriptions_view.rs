//! Account- and List-ID-scoped Subscriptions screen (`Layer2`) with separated
//! unsubscribe requests, truthful per-route outcomes, and frozen cleanup review.

use gpui_kit::assets::IconName;
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    Context, Entity, EventEmitter, Hsla, InteractiveElement as _, IntoElement, ParentElement as _,
    Render, StatefulInteractiveElement as _, Styled as _, Subscription, Window, div, px,
};

use crate::store::triage::unix_now;
use crate::store::{
    CleanupAction, MailStore, SubscriptionCleanupPlan, SubscriptionItem,
    SubscriptionRequestOutcome, SubscriptionRoute,
};
use crate::ui::atoms::{action_btn, empty_state, hairline_h, sender_avatar, surface};
use crate::ui::icons;
use crate::ui::tokens::{
    ButtonTone, RADIUS_MD, RADIUS_PILL, RADIUS_SM, S2Tokens, SP_4, SP_6, SP_8, SP_12, SP_16,
    SurfaceLayer, TYPE_BODY_S, TYPE_DETAIL, TYPE_TITLE_M, TYPE_TITLE_S, WEIGHT_BOLD, WEIGHT_MEDIUM,
};

/// Events emitted by [`SubscriptionsView`].
#[derive(Clone, Debug)]
pub enum SubscriptionsEvent {
    Close,
}

pub struct SubscriptionsView {
    store: Entity<MailStore>,
    feedback: Option<String>,
    review_plan: Option<SubscriptionCleanupPlan>,
    _obs: Subscription,
}

impl EventEmitter<SubscriptionsEvent> for SubscriptionsView {}

impl SubscriptionsView {
    pub fn new(store: Entity<MailStore>, cx: &mut Context<Self>) -> Self {
        let obs = cx.observe(&store, |_, _, cx| cx.notify());
        Self {
            store,
            feedback: None,
            review_plan: None,
            _obs: obs,
        }
    }
}

fn pill(bg: Hsla, fg: Hsla, text: impl Into<String>) -> gpui_kit::Div {
    div()
        .flex_shrink_0()
        .px(px(SP_8))
        .py(px(2.0))
        .rounded(px(RADIUS_PILL))
        .bg(bg)
        .text_color(fg)
        .text_size(px(TYPE_DETAIL))
        .font_weight(WEIGHT_MEDIUM)
        .child(text.into())
}

fn banner_strip(tokens: &S2Tokens, fg: Hsla, size: f32, py_px: f32, text: String) -> gpui_kit::Div {
    div()
        .w_full()
        .px(px(SP_16))
        .py(px(py_px))
        .bg(tokens.gray_75)
        .text_color(fg)
        .text_size(px(size))
        .font_weight(WEIGHT_MEDIUM)
        .child(text)
}

fn route_badge(tokens: &S2Tokens, route: SubscriptionRoute) -> gpui_kit::Div {
    match route {
        SubscriptionRoute::OneClickPost => {
            pill(tokens.positive_soft, tokens.positive, "One-click POST")
        }
        SubscriptionRoute::Mailto => pill(tokens.accent_soft, tokens.informative, "Mailto"),
        SubscriptionRoute::WebPage => pill(tokens.notice_soft, tokens.notice, "Web page"),
        SubscriptionRoute::None => pill(tokens.gray_100, tokens.text_muted, "No route"),
    }
}

fn outcome_badge(tokens: &S2Tokens, outcome: &SubscriptionRequestOutcome) -> Option<gpui_kit::Div> {
    match outcome {
        SubscriptionRequestOutcome::Idle => None,
        SubscriptionRequestOutcome::InFlight { route } => Some(pill(
            tokens.accent_soft,
            tokens.informative,
            format!("Sending ({route})…"),
        )),
        SubscriptionRequestOutcome::Accepted { route, .. } => Some(pill(
            tokens.positive_soft,
            tokens.positive,
            format!("Accepted ({route})"),
        )),
        SubscriptionRequestOutcome::RequestQueued { route, .. } => Some(pill(
            tokens.accent_soft,
            tokens.informative,
            format!("Queued ({route})"),
        )),
        SubscriptionRequestOutcome::WebOpened { .. } => Some(pill(
            tokens.notice_soft,
            tokens.notice,
            "Web opened · unconfirmed",
        )),
        SubscriptionRequestOutcome::Failed { .. } => {
            Some(pill(tokens.negative_soft, tokens.negative, "Failed"))
        }
    }
}

fn format_human_reply(ts: Option<i64>, now: i64) -> String {
    let Some(at) = ts else {
        return "No replies".into();
    };
    match (now - at).max(0) / 86_400 {
        0 => "Replied today".into(),
        1 => "Replied 1d ago".into(),
        days => format!("Replied {days}d ago"),
    }
}

fn outcome_summary_line(items: &[SubscriptionItem]) -> Option<String> {
    let (mut in_flight, mut accepted, mut queued, mut web_opened, mut failed) = (0, 0, 0, 0, 0);
    for item in items {
        match item.outcome {
            SubscriptionRequestOutcome::Idle => {}
            SubscriptionRequestOutcome::InFlight { .. } => in_flight += 1,
            SubscriptionRequestOutcome::Accepted { .. } => accepted += 1,
            SubscriptionRequestOutcome::RequestQueued { .. } => queued += 1,
            SubscriptionRequestOutcome::WebOpened { .. } => web_opened += 1,
            SubscriptionRequestOutcome::Failed { .. } => failed += 1,
        }
    }
    let mut parts = Vec::new();
    if in_flight > 0 {
        parts.push(format!("{in_flight} in flight"));
    }
    if accepted > 0 {
        parts.push(format!("{accepted} accepted"));
    }
    if queued > 0 {
        parts.push(format!("{queued} queued"));
    }
    if web_opened > 0 {
        parts.push(format!("{web_opened} web opened (unconfirmed)"));
    }
    if failed > 0 {
        parts.push(format!("{failed} failed"));
    }
    (!parts.is_empty()).then(|| parts.join(" · "))
}

fn render_review_panel(
    tokens: &S2Tokens,
    plan: &SubscriptionCleanupPlan,
    store_handle: Entity<MailStore>,
    view: Entity<SubscriptionsView>,
) -> gpui_kit::Div {
    let is_trash = plan.action == CleanupAction::Trash;
    let action_name = if is_trash { "Trash" } else { "Archive" };
    let title = format!(
        "Review {action_name} — {} thread(s) ({} msg)",
        plan.total_threads, plan.total_messages
    );
    let confirm_label = format!("Confirm {action_name} ({})", plan.total_threads);

    let mut panel = div()
        .w_full()
        .px(px(SP_16))
        .py(px(SP_12))
        .bg(tokens.gray_75)
        .flex()
        .flex_col()
        .gap(px(SP_8))
        .child(
            div()
                .flex()
                .flex_row()
                .items_center()
                .justify_between()
                .gap(px(SP_8))
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .gap(px(2.0))
                        .child(div().text_size(px(TYPE_TITLE_S)).font_weight(WEIGHT_BOLD).text_color(tokens.text_primary).child(title))
                        .child(div().text_size(px(TYPE_DETAIL)).text_color(tokens.text_muted).child("Nothing has moved yet. Only the exact frozen targets listed below will move.")),
                )
                .child(
                    div()
                        .flex()
                        .flex_row()
                        .items_center()
                        .gap(px(SP_6))
                        .child({
                            let v = view.clone();
                            action_btn("subs-review-cancel", tokens, ButtonTone::Quiet, Some(IconName::Close), Some("Cancel"), None, false, move |_, cx| {
                                v.update(cx, |this, cx| {
                                    this.review_plan = None;
                                    cx.notify();
                                });
                            })
                        })
                        .when(plan.total_threads > 0, |el| {
                            let sh = store_handle.clone();
                            let v = view.clone();
                            let frozen = plan.clone();
                            el.child(action_btn(
                                "subs-review-confirm",
                                tokens,
                                if is_trash { ButtonTone::Negative } else { ButtonTone::Primary },
                                Some(if is_trash { IconName::Trash } else { IconName::Archive }),
                                Some(&confirm_label),
                                None,
                                false,
                                move |_, cx| {
                                    let msg = sh.update(cx, |s, cx| {
                                        let out = s.execute_subscription_cleanup_plan(&frozen);
                                        cx.notify();
                                        out
                                    });
                                    v.update(cx, |this, cx| {
                                        this.review_plan = None;
                                        this.feedback = Some(msg);
                                        cx.notify();
                                    });
                                },
                            ))
                        }),
                ),
        );

    for (sidx, scope) in plan.scopes.iter().enumerate() {
        let list_label = scope
            .list_id
            .as_deref()
            .map(|l| format!("list:{l}"))
            .unwrap_or_else(|| "sender-scoped".into());
        let folder_label = if scope.folders.is_empty() {
            "none".into()
        } else {
            scope.folders.join(", ")
        };
        let uid_preview: String = scope
            .target_threads
            .iter()
            .take(5)
            .map(|t| {
                format!(
                    "{}:#{}",
                    t.folder_path,
                    t.uids.first().copied().unwrap_or(0)
                )
            })
            .collect::<Vec<_>>()
            .join(", ");

        panel = panel.child(
            div()
                .id(("subs-review-scope", sidx))
                .w_full()
                .px(px(SP_12))
                .py(px(SP_8))
                .rounded(px(RADIUS_MD))
                .border_1()
                .border_color(tokens.border)
                .bg(tokens.gray_25)
                .flex()
                .flex_col()
                .gap(px(SP_4))
                .child(
                    div()
                        .flex()
                        .flex_row()
                        .items_center()
                        .flex_wrap()
                        .gap(px(SP_6))
                        .child(pill(
                            tokens.accent_soft,
                            tokens.informative,
                            scope.account_label.clone(),
                        ))
                        .child(
                            div()
                                .text_size(px(TYPE_BODY_S))
                                .font_weight(WEIGHT_BOLD)
                                .text_color(tokens.text_primary)
                                .child(format!("{} <{}>", scope.sender_name, scope.sender_email)),
                        )
                        .child(pill(tokens.gray_100, tokens.text_secondary, list_label))
                        .child(pill(
                            tokens.gray_100,
                            tokens.text_primary,
                            format!("{} thread(s) · {folder_label}", scope.target_threads.len()),
                        ))
                        .when(scope.excluded_protected_receipts > 0, |el| {
                            el.child(pill(
                                tokens.notice_soft,
                                tokens.notice,
                                format!(
                                    "{} receipt(s) protected",
                                    scope.excluded_protected_receipts
                                ),
                            ))
                        })
                        .when(scope.excluded_other_accounts > 0, |el| {
                            el.child(pill(
                                tokens.gray_100,
                                tokens.text_muted,
                                format!(
                                    "{} in other account(s) untouched",
                                    scope.excluded_other_accounts
                                ),
                            ))
                        })
                        .when(scope.excluded_unmatched_list > 0, |el| {
                            el.child(pill(
                                tokens.gray_100,
                                tokens.text_muted,
                                format!("{} non-list untouched", scope.excluded_unmatched_list),
                            ))
                        }),
                )
                .when(!scope.sample_subjects.is_empty(), |el| {
                    el.child(
                        div()
                            .text_size(px(TYPE_DETAIL))
                            .text_color(tokens.text_secondary)
                            .truncate()
                            .child(format!("Subjects: {}", scope.sample_subjects.join(" · "))),
                    )
                })
                .when(!uid_preview.is_empty(), |el| {
                    el.child(
                        div()
                            .text_size(px(TYPE_DETAIL))
                            .text_color(tokens.text_muted)
                            .truncate()
                            .child(format!("Frozen IDs: {uid_preview}")),
                    )
                }),
        );
    }

    panel
}

impl Render for SubscriptionsView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let store = self.store.read(cx);
        let tokens = S2Tokens::from_prefs(window, store.prefs());
        let items: Vec<SubscriptionItem> = store.subscriptions().to_vec();
        let now = unix_now();

        let selected_count = items.iter().filter(|i| i.selected).count();
        let selected_actionable = items
            .iter()
            .filter(|i| i.selected && !i.outcome.is_accepted() && !i.outcome.is_in_flight())
            .count();
        let active_count = items.iter().filter(|i| !i.unsubscribed).count();
        let all_selected = !items.is_empty() && selected_count == items.len();
        let outcome_summary = outcome_summary_line(&items);

        let store_handle = self.store.clone();
        let view = cx.entity();
        let unsub_label = format!("Unsubscribe ({selected_actionable})");
        let archive_label = format!("Review archive ({selected_count})");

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
                            "subs-back",
                            &tokens,
                            ButtonTone::Quiet,
                            Some(IconName::ArrowLeft),
                            Some("Inbox"),
                            None,
                            false,
                            move |_, cx| {
                                v.update(cx, |_, cx| cx.emit(SubscriptionsEvent::Close));
                            },
                        )
                    })
                    .child(
                        div()
                            .text_size(px(TYPE_TITLE_M))
                            .font_weight(WEIGHT_BOLD)
                            .text_color(tokens.text_primary)
                            .child("Subscriptions"),
                    )
                    .child(pill(
                        tokens.gray_100,
                        tokens.text_muted,
                        format!("{active_count} active"),
                    )),
            )
            .child(
                div()
                    .flex()
                    .flex_row()
                    .items_center()
                    .gap(px(SP_6))
                    .when(!items.is_empty(), |el| {
                        let sh = store_handle.clone();
                        let next_sel = !all_selected;
                        el.child(action_btn(
                            "subs-select-all",
                            &tokens,
                            ButtonTone::Quiet,
                            Some(IconName::Check),
                            Some(if all_selected { "Clear" } else { "Select All" }),
                            None,
                            false,
                            move |_, cx| {
                                sh.update(cx, |s, cx| {
                                    s.select_all_subscriptions(next_sel);
                                    cx.notify();
                                });
                            },
                        ))
                    })
                    .when(selected_actionable > 0, |el| {
                        let sh = store_handle.clone();
                        let v = view.clone();
                        el.child(action_btn(
                            "subs-bulk-unsub",
                            &tokens,
                            ButtonTone::Primary,
                            Some(IconName::Bell),
                            Some(&unsub_label),
                            None,
                            false,
                            move |_, cx| {
                                let msg = sh.update(cx, |s, cx| {
                                    let out = s.unsubscribe_selected_subscriptions();
                                    cx.notify();
                                    out
                                });
                                v.update(cx, |this, cx| {
                                    this.feedback = Some(msg);
                                    cx.notify();
                                });
                            },
                        ))
                    })
                    .when(selected_count > 0, |el| {
                        let (sh_a, v_a) = (store_handle.clone(), view.clone());
                        let (sh_t, v_t) = (store_handle.clone(), view.clone());
                        el.child(action_btn(
                            "subs-review-archive",
                            &tokens,
                            ButtonTone::Secondary,
                            Some(IconName::Archive),
                            Some(&archive_label),
                            None,
                            false,
                            move |_, cx| {
                                let plan = sh_a
                                    .read(cx)
                                    .prepare_selected_subscription_cleanup(CleanupAction::Archive);
                                v_a.update(cx, |this, cx| {
                                    this.review_plan = Some(plan);
                                    cx.notify();
                                });
                            },
                        ))
                        .child(action_btn(
                            "subs-review-trash",
                            &tokens,
                            ButtonTone::Quiet,
                            Some(IconName::Trash),
                            Some("Review trash"),
                            None,
                            false,
                            move |_, cx| {
                                let plan = sh_t
                                    .read(cx)
                                    .prepare_selected_subscription_cleanup(CleanupAction::Trash);
                                v_t.update(cx, |this, cx| {
                                    this.review_plan = Some(plan);
                                    cx.notify();
                                });
                            },
                        ))
                    }),
            );

        let body: gpui_kit::AnyElement = if items.is_empty() {
            empty_state(
                &tokens,
                IconName::Bell,
                "No newsletter subscriptions found",
                "Mailing lists with List-Id or List-Unsubscribe headers appear here per account.",
            )
            .into_any_element()
        } else {
            let mut list = div()
                .id("subscriptions-scroll")
                .flex_1()
                .min_h_0()
                .w_full()
                .overflow_y_scroll()
                .px(px(SP_16))
                .py(px(SP_12))
                .flex()
                .flex_col()
                .gap(px(SP_6));

            for (idx, item) in items.iter().enumerate() {
                let sh_sel = store_handle.clone();
                let (sh_unsub, v_unsub) = (store_handle.clone(), view.clone());
                let (sh_clean, v_clean) = (store_handle.clone(), view.clone());
                let route = item.primary_route();
                let hover_bg = tokens.hover_bg;

                let folder_str = if item.folders.is_empty() {
                    "INBOX".to_owned()
                } else {
                    item.folders.join(", ")
                };
                let meta_line = format!(
                    "{} · {} msg · {} · {}",
                    item.sender_email,
                    item.count,
                    folder_str,
                    format_human_reply(item.last_human_interaction_ts, now),
                );
                let sample_line = match &item.outcome {
                    SubscriptionRequestOutcome::Failed { error, .. } => {
                        Some((tokens.negative, format!("Error: {error}")))
                    }
                    _ if !item.sample_subjects.is_empty() => Some((
                        tokens.text_muted,
                        format!(
                            "Samples: {}",
                            item.sample_subjects
                                .iter()
                                .take(2)
                                .cloned()
                                .collect::<Vec<_>>()
                                .join(" · ")
                        ),
                    )),
                    _ => None,
                };
                let unsub_btn = if item.outcome.is_accepted() || item.outcome.is_in_flight() {
                    None
                } else {
                    match (&item.outcome, route) {
                        (
                            SubscriptionRequestOutcome::WebOpened { .. },
                            SubscriptionRoute::WebPage,
                        ) => Some(("Reopen page", IconName::ExternalLink)),
                        (_, SubscriptionRoute::OneClickPost) => {
                            Some(("Unsubscribe", IconName::Bell))
                        }
                        (_, SubscriptionRoute::Mailto) => Some(("Send request", IconName::Bell)),
                        (_, SubscriptionRoute::WebPage) => {
                            Some(("Open page", IconName::ExternalLink))
                        }
                        (_, SubscriptionRoute::None) => None,
                    }
                };

                list = list.child(
                    div()
                        .id(("sub-row", idx))
                        .w_full()
                        .px(px(SP_12))
                        .py(px(SP_8))
                        .rounded(px(RADIUS_MD))
                        .border_1()
                        .border_color(tokens.border)
                        .bg(if item.selected {
                            tokens.selected_bg
                        } else {
                            tokens.gray_25
                        })
                        .hover(move |s| s.bg(hover_bg))
                        .flex()
                        .flex_row()
                        .items_center()
                        .gap(px(SP_12))
                        .child(
                            div()
                                .id(("sub-check", idx))
                                .w(px(18.0))
                                .h(px(18.0))
                                .rounded(px(RADIUS_SM))
                                .border_1()
                                .border_color(if item.selected {
                                    tokens.accent
                                } else {
                                    tokens.border_strong
                                })
                                .bg(if item.selected {
                                    tokens.accent
                                } else {
                                    tokens.gray_25
                                })
                                .flex()
                                .items_center()
                                .justify_center()
                                .cursor_pointer()
                                .when(item.selected, |el| {
                                    el.child(icons::icon(IconName::Check, 12.0, tokens.on_accent))
                                })
                                .on_click(move |_, _, cx| {
                                    sh_sel.update(cx, |s, cx| {
                                        s.toggle_subscription_select(idx);
                                        cx.notify();
                                    });
                                }),
                        )
                        .child(sender_avatar(
                            &tokens,
                            &item.sender_name,
                            &item.sender_email,
                            None,
                            32.0,
                        ))
                        .child(
                            div()
                                .flex_1()
                                .min_w_0()
                                .flex()
                                .flex_col()
                                .gap(px(2.0))
                                .child(
                                    div()
                                        .flex()
                                        .flex_row()
                                        .items_center()
                                        .flex_wrap()
                                        .gap(px(SP_6))
                                        .child(
                                            div()
                                                .text_size(px(TYPE_TITLE_S))
                                                .font_weight(WEIGHT_BOLD)
                                                .text_color(tokens.text_primary)
                                                .truncate()
                                                .child(item.sender_name.clone()),
                                        )
                                        .child(pill(
                                            tokens.accent_soft,
                                            tokens.informative,
                                            item.account_label.clone(),
                                        ))
                                        .when_some(item.list_id.as_ref(), |el, lid| {
                                            el.child(pill(
                                                tokens.gray_100,
                                                tokens.text_secondary,
                                                format!("list:{lid}"),
                                            ))
                                        })
                                        .child(route_badge(&tokens, route))
                                        .when(item.protected_receipt_count > 0, |el| {
                                            el.child(pill(
                                                tokens.notice_soft,
                                                tokens.notice,
                                                format!(
                                                    "{} receipt(s) protected",
                                                    item.protected_receipt_count
                                                ),
                                            ))
                                        }),
                                )
                                .child(
                                    div()
                                        .text_size(px(TYPE_DETAIL))
                                        .text_color(tokens.text_secondary)
                                        .truncate()
                                        .child(meta_line),
                                )
                                .when_some(sample_line, |el, (color, text)| {
                                    el.child(
                                        div()
                                            .text_size(px(TYPE_DETAIL))
                                            .text_color(color)
                                            .truncate()
                                            .child(text),
                                    )
                                }),
                        )
                        .child(
                            div()
                                .flex()
                                .flex_row()
                                .items_center()
                                .gap(px(SP_6))
                                .when_some(outcome_badge(&tokens, &item.outcome), |el, badge| {
                                    el.child(badge)
                                })
                                .when_some(unsub_btn, |el, (lbl, ico)| {
                                    el.child(action_btn(
                                        ("sub-unsub-one", idx),
                                        &tokens,
                                        ButtonTone::Secondary,
                                        Some(ico),
                                        Some(lbl),
                                        None,
                                        false,
                                        move |_, cx| {
                                            let msg = sh_unsub.update(cx, |s, cx| {
                                                let res = s.unsubscribe_single_subscription(idx);
                                                cx.notify();
                                                res
                                            });
                                            v_unsub.update(cx, |this, cx| {
                                                this.feedback = Some(msg);
                                                cx.notify();
                                            });
                                        },
                                    ))
                                })
                                .child(action_btn(
                                    ("sub-review-one", idx),
                                    &tokens,
                                    ButtonTone::Quiet,
                                    Some(IconName::Archive),
                                    Some("Archive…"),
                                    None,
                                    false,
                                    move |_, cx| {
                                        let plan =
                                            sh_clean.read(cx).prepare_subscription_cleanup_plan(
                                                &[idx],
                                                CleanupAction::Archive,
                                            );
                                        v_clean.update(cx, |this, cx| {
                                            this.review_plan = Some(plan);
                                            cx.notify();
                                        });
                                    },
                                )),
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
            .when_some(outcome_summary, |el, summary| {
                el.child(banner_strip(
                    &tokens,
                    tokens.text_secondary,
                    TYPE_DETAIL,
                    SP_6,
                    summary,
                ))
                .child(hairline_h(&tokens))
            })
            .when_some(self.feedback.as_ref(), |el, msg| {
                el.child(banner_strip(
                    &tokens,
                    tokens.text_primary,
                    TYPE_BODY_S,
                    SP_8,
                    msg.clone(),
                ))
                .child(hairline_h(&tokens))
            })
            .when_some(self.review_plan.as_ref(), |el, plan| {
                el.child(render_review_panel(
                    &tokens,
                    plan,
                    store_handle.clone(),
                    view.clone(),
                ))
                .child(hairline_h(&tokens))
            })
            .child(body)
    }
}
