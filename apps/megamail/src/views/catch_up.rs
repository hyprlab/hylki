//! Business-owner Catch-up overview & Paper Trail financial ledger (`Layer2`).
//!
//! Answers "What needs my decision, by when, and why?" without marking unread
//! mail seen until the user deliberately jumps to a source conversation.

use gpui_kit::assets::IconName;
use gpui_kit::component::menu::{DropdownMenu as _, PopupMenuItem};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    Context, Div, ElementId, Entity, EventEmitter, InteractiveElement as _, IntoElement,
    ParentElement as _, Render, Stateful, StatefulInteractiveElement as _, Styled as _,
    Subscription, Window, div, px,
};

use crate::store::catch_up::{CatchUpFilter, CatchUpItem, CatchUpSnapshot, PaperTrailRecord};
use crate::store::triage::{PaperTrailKind, snooze_until_ts, unix_now};
use crate::store::{DmarcStatus, FolderKind, MailStore, SnoozePreset};
use crate::ui::atoms::{
    action_btn, empty_state, hairline_h, kit_btn, pill_tag, row_bond, row_peer, section_header,
    sender_avatar, status_dot, surface,
};
use crate::ui::icons;
use crate::ui::tokens::{
    ButtonTone, S2Tokens, SP_6, SP_8, SP_12, SP_16, SP_24, SurfaceLayer, TYPE_BODY_S, TYPE_DETAIL,
    TYPE_HEADING, TYPE_TITLE_M, TYPE_TITLE_S, WEIGHT_BOLD, WEIGHT_MEDIUM,
};

/// Events emitted from [`CatchUpView`] back to [`WorkspaceView`].
#[derive(Clone, Debug)]
pub enum CatchUpEvent {
    Close,
    OpenThread(String),
    OpenFolder(FolderKind),
    OpenAgentDraft(String),
    OpenSubscriptions,
}

pub struct CatchUpView {
    store: Entity<MailStore>,
    filter: CatchUpFilter,
    page_size: usize,
    group_finance_by_vendor: bool,
    show_resolved: bool,
    snapshot: Option<CatchUpSnapshot>,
    refresh: Option<gpui_kit::Task<()>>,
    _obs: Subscription,
}

impl EventEmitter<CatchUpEvent> for CatchUpView {}

fn unread_slot(tokens: &S2Tokens, unread: bool) -> Div {
    div()
        .w(px(10.0))
        .flex()
        .items_center()
        .justify_center()
        .flex_shrink_0()
        .when(unread, |el| el.child(status_dot(tokens)))
}

fn row_shell(id: impl Into<ElementId>, tokens: &S2Tokens) -> Stateful<Div> {
    let hover_bg = tokens.hover_bg;
    div()
        .id(id)
        .w_full()
        .px(px(SP_8))
        .py(px(SP_12))
        .border_b_1()
        .border_color(tokens.border)
        .flex()
        .flex_row()
        .items_center()
        .gap(px(SP_12))
        .hover(move |s| s.bg(hover_bg))
}

impl CatchUpView {
    pub fn new(store: Entity<MailStore>, cx: &mut Context<Self>) -> Self {
        let revision = |s: &MailStore| (s.list_version(), s.nav_version(), s.detail_version());
        let mut previous = revision(store.read(cx));
        let obs = cx.observe(&store, move |this, store, cx| {
            let next = revision(store.read(cx));
            if previous != next {
                previous = next;
                this.refresh(cx);
            }
        });
        let mut view = Self {
            store,
            snapshot: None,
            refresh: None,
            filter: CatchUpFilter::All,
            page_size: 24,
            group_finance_by_vendor: true,
            show_resolved: false,
            _obs: obs,
        };
        view.refresh(cx);
        view
    }

    fn refresh(&mut self, cx: &mut Context<Self>) {
        let compute = self.store.read(cx).prepare_catch_up();
        self.snapshot = None;
        self.refresh = Some(cx.spawn(async move |weak, cx| {
            let snapshot = cx
                .background_executor()
                .spawn(async move { compute() })
                .await;
            let _ = weak.update(cx, |this, cx| {
                this.snapshot = Some(snapshot);
                cx.notify();
            });
        }));
        cx.notify();
    }

    fn render_kpi_strip(
        &self,
        tokens: &S2Tokens,
        snap: &CatchUpSnapshot,
        view: &Entity<Self>,
    ) -> Div {
        let total = snap.open_count;
        let specs: [(CatchUpFilter, usize, IconName); 5] = [
            (CatchUpFilter::All, total, IconName::LayoutDashboard),
            (
                CatchUpFilter::OweReply,
                snap.owe_reply_count,
                IconName::Reply,
            ),
            (CatchUpFilter::Waiting, snap.waiting_count, IconName::Clock),
            (
                CatchUpFilter::Finance,
                snap.finance_attention_count,
                IconName::FileText,
            ),
            (
                CatchUpFilter::Deadlines,
                snap.deadlines_count,
                IconName::TriangleAlert,
            ),
        ];

        let mut strip = div()
            .w_full()
            .flex()
            .flex_row()
            .flex_wrap()
            .gap(px(SP_8))
            .py(px(SP_12));
        for (kind, count, ic) in specs {
            let active = self.filter == kind;
            let v = view.clone();
            let (bg, border, fg) = if active {
                (tokens.selected_bg, tokens.border_strong, tokens.selected_fg)
            } else {
                (
                    tokens.surface(SurfaceLayer::Layer1),
                    tokens.border,
                    tokens.text_primary,
                )
            };
            let hover_bg = tokens.hover_bg;
            strip = strip.child(
                div()
                    .id(("catchup-kpi", kind as usize))
                    .flex_1()
                    .min_w(px(124.0))
                    .px(px(SP_12))
                    .py(px(SP_8))
                    .rounded(px(tokens.radius_md()))
                    .bg(bg)
                    .border_1()
                    .border_color(border)
                    .cursor_pointer()
                    .hover(move |s| s.bg(hover_bg))
                    .flex()
                    .flex_row()
                    .items_center()
                    .justify_between()
                    .gap(px(SP_8))
                    .child(
                        row_bond(tokens).child(icons::icon(ic, 14.0, fg)).child(
                            div()
                                .text_size(px(TYPE_BODY_S))
                                .font_weight(if active { WEIGHT_BOLD } else { WEIGHT_MEDIUM })
                                .text_color(fg)
                                .child(kind.label()),
                        ),
                    )
                    .child(
                        div()
                            .text_size(px(TYPE_TITLE_M))
                            .font_weight(WEIGHT_BOLD)
                            .text_color(fg)
                            .child(count.to_string()),
                    )
                    .on_click(move |_, _, cx| {
                        v.update(cx, |this, cx| {
                            this.filter = kind;
                            this.page_size = 24;
                            cx.notify();
                        });
                    }),
            );
        }
        strip
    }

    fn render_task_row(
        &self,
        id_prefix: &'static str,
        idx: usize,
        item: &CatchUpItem,
        tokens: &S2Tokens,
        owner_default: &str,
        view: &Entity<Self>,
    ) -> Stateful<Div> {
        let (tid_open, tid_res, tid_menu) = (
            item.thread_id.clone(),
            item.thread_id.clone(),
            item.thread_id.clone(),
        );
        let (resolved, has_owner) = (item.resolved, item.owner.is_some());
        let owner_choice = owner_default.to_owned();
        let (store_res, store_menu) = (self.store.clone(), self.store.clone());
        let (v_open, v_menu) = (view.clone(), view.clone());
        let (reason_bg, reason_fg) = if item.priority == 0 || item.is_overdue {
            (tokens.negative_soft, tokens.negative)
        } else if item.priority == 1 {
            (tokens.notice_soft, tokens.notice)
        } else {
            (tokens.gray_100, tokens.text_secondary)
        };

        // Keep deliberate OpenThread strictly on the left content area so clicking Resolve / `…`
        // can never bubble and accidentally mark an unread message seen.
        let main_jump = div()
            .id((id_prefix, idx * 3))
            .flex_1()
            .min_w_0()
            .cursor_pointer()
            .flex()
            .flex_row()
            .items_center()
            .gap(px(SP_12))
            .on_click(move |_, _, cx| {
                v_open.update(cx, |_, cx| {
                    cx.emit(CatchUpEvent::OpenThread(tid_open.clone()))
                });
            })
            .child(unread_slot(tokens, item.unread))
            .child(sender_avatar(
                tokens,
                &item.sender_name,
                &item.sender_email,
                item.avatar_path.as_deref(),
                30.0,
            ))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .flex()
                    .flex_col()
                    .gap(px(2.0))
                    .child(
                        row_bond(tokens)
                            .min_w_0()
                            .child(
                                div()
                                    .min_w_0()
                                    .truncate()
                                    .text_size(px(TYPE_TITLE_S))
                                    .font_weight(if item.unread {
                                        WEIGHT_BOLD
                                    } else {
                                        WEIGHT_MEDIUM
                                    })
                                    .text_color(if resolved {
                                        tokens.text_muted
                                    } else {
                                        tokens.text_primary
                                    })
                                    .child(item.subject.clone()),
                            )
                            .when(
                                matches!(item.dmarc, DmarcStatus::Fail | DmarcStatus::Suspicious),
                                |el| {
                                    el.child(icons::icon(
                                        IconName::ShieldAlert,
                                        13.0,
                                        tokens.negative,
                                    ))
                                },
                            )
                            .when(item.has_attachments, |el| {
                                el.child(icons::icon(IconName::Paperclip, 13.0, tokens.text_muted))
                            }),
                    )
                    .child(
                        row_bond(tokens)
                            .min_w_0()
                            .flex_wrap()
                            .child(
                                div()
                                    .min_w_0()
                                    .truncate()
                                    .text_size(px(TYPE_DETAIL))
                                    .text_color(tokens.text_muted)
                                    .child(format!(
                                        "{} · {} · {}",
                                        item.sender_name, item.account_label, item.timestamp
                                    )),
                            )
                            .when_some(item.owner.as_ref(), |el, owner| {
                                el.child(pill_tag(
                                    tokens,
                                    tokens.gray_100,
                                    tokens.text_secondary,
                                    format!("Owner: {owner}"),
                                ))
                            }),
                    ),
            )
            .child(pill_tag(tokens, reason_bg, reason_fg, item.reason.clone()));

        row_shell((id_prefix, idx * 3 + 1), tokens)
            .child(main_jump)
            .child(
                row_bond(tokens)
                    .flex_shrink_0()
                    .child(
                        kit_btn(
                            (id_prefix, idx * 3 + 2),
                            ButtonTone::Quiet,
                            Some(IconName::Check),
                            Some(if resolved { "Reopen" } else { "Resolve" }),
                            Some("Toggle resolution without marking mail read"),
                        )
                        .on_click(move |_, _, cx| {
                            store_res.update(cx, |s, cx| {
                                s.set_catch_up_resolved(&tid_res, !resolved);
                                cx.notify();
                            });
                        }),
                    )
                    .child(
                        kit_btn(
                            (id_prefix, idx + 50_000),
                            ButtonTone::Quiet,
                            Some(IconName::Ellipsis),
                            None,
                            Some("Set due date, owner, or snooze"),
                        )
                        .dropdown_menu(move |mut menu, _, _| {
                            let (tid, v_o) = (tid_menu.clone(), v_menu.clone());
                            menu = menu
                                .item(
                                    PopupMenuItem::new("Open source thread")
                                        .icon(IconName::ExternalLink)
                                        .on_click(move |_, _, cx| {
                                            v_o.update(cx, |_, cx| {
                                                cx.emit(CatchUpEvent::OpenThread(tid.clone()))
                                            })
                                        }),
                                )
                                .separator();
                            for (label, preset) in [
                                ("Due tomorrow", SnoozePreset::TomorrowMorning),
                                ("Due in 3 days", SnoozePreset::ThreeDays),
                                ("Due next week", SnoozePreset::NextWeek),
                            ] {
                                let (sh, tid) = (store_menu.clone(), tid_menu.clone());
                                menu = menu.item(
                                    PopupMenuItem::new(label).icon(IconName::Clock).on_click(
                                        move |_, _, cx| {
                                            sh.update(cx, |s, cx| {
                                                s.set_catch_up_due(
                                                    &tid,
                                                    Some(snooze_until_ts(preset, unix_now())),
                                                );
                                                cx.notify();
                                            });
                                        },
                                    ),
                                );
                            }
                            let (sh_cd, tid_cd) = (store_menu.clone(), tid_menu.clone());
                            menu = menu
                                .item(PopupMenuItem::new("Clear due date").on_click(
                                    move |_, _, cx| {
                                        sh_cd.update(cx, |s, cx| {
                                            s.set_catch_up_due(&tid_cd, None);
                                            cx.notify();
                                        });
                                    },
                                ))
                                .separator();
                            for preset in SnoozePreset::ALL {
                                let (sh, tid) = (store_menu.clone(), tid_menu.clone());
                                menu = menu.item(
                                    PopupMenuItem::new(format!("Snooze · {}", preset.label()))
                                        .on_click(move |_, _, cx| {
                                            sh.update(cx, |s, cx| {
                                                s.snooze_thread_quiet(&tid, preset);
                                                cx.notify();
                                            });
                                        }),
                                );
                            }
                            let (sh_o, tid_o) = (store_menu.clone(), tid_menu.clone());
                            let own_val = (!has_owner).then(|| owner_choice.clone());
                            menu.separator().item(
                                PopupMenuItem::new(if has_owner {
                                    "Clear owner".to_owned()
                                } else {
                                    format!("Assign owner: {owner_choice}")
                                })
                                .icon(IconName::User)
                                .on_click(move |_, _, cx| {
                                    sh_o.update(cx, |s, cx| {
                                        s.set_catch_up_owner(&tid_o, own_val.clone());
                                        cx.notify();
                                    });
                                }),
                            )
                        }),
                    ),
            )
    }

    fn render_finance_row(
        &self,
        idx: usize,
        rec: &PaperTrailRecord,
        tokens: &S2Tokens,
        view: &Entity<Self>,
    ) -> Stateful<Div> {
        let (tid_open, key_rev, key_paid) = (
            rec.thread_id.clone(),
            rec.document_key.clone(),
            rec.document_key.clone(),
        );
        let (sh_rev, sh_paid, v_open) = (self.store.clone(), self.store.clone(), view.clone());
        let (kind_bg, kind_fg) = match rec.kind {
            PaperTrailKind::FailedCharge => (tokens.negative_soft, tokens.negative),
            PaperTrailKind::Refund => (tokens.positive_soft, tokens.positive),
            PaperTrailKind::Invoice | PaperTrailKind::Tax => (tokens.notice_soft, tokens.notice),
            _ => (tokens.gray_100, tokens.text_secondary),
        };

        let jump = div()
            .id(("catchup-fin-open", idx))
            .flex_1()
            .min_w_0()
            .cursor_pointer()
            .flex()
            .flex_row()
            .items_center()
            .gap(px(SP_12))
            .on_click(move |_, _, cx| {
                v_open.update(cx, |_, cx| {
                    cx.emit(CatchUpEvent::OpenThread(tid_open.clone()))
                });
            })
            .child(unread_slot(tokens, rec.unread))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .flex()
                    .flex_col()
                    .gap(px(2.0))
                    .child(
                        row_bond(tokens)
                            .min_w_0()
                            .flex_wrap()
                            .child(
                                div()
                                    .text_size(px(TYPE_TITLE_S))
                                    .font_weight(WEIGHT_BOLD)
                                    .text_color(tokens.text_primary)
                                    .child(rec.vendor.clone()),
                            )
                            .child(pill_tag(tokens, kind_bg, kind_fg, rec.kind.label()))
                            .when(rec.is_overdue, |el| {
                                el.child(pill_tag(
                                    tokens,
                                    tokens.negative_soft,
                                    tokens.negative,
                                    "Overdue",
                                ))
                            })
                            .when(rec.duplicate, |el| {
                                el.child(pill_tag(
                                    tokens,
                                    tokens.notice_soft,
                                    tokens.notice,
                                    "Duplicate",
                                ))
                            })
                            .when(rec.missing_receipt, |el| {
                                el.child(pill_tag(
                                    tokens,
                                    tokens.notice_soft,
                                    tokens.notice,
                                    "Missing receipt",
                                ))
                            })
                            .when_some(rec.due_label.as_ref(), |el, due| {
                                el.child(pill_tag(
                                    tokens,
                                    tokens.gray_100,
                                    tokens.text_secondary,
                                    due.clone(),
                                ))
                            }),
                    )
                    .child(
                        div()
                            .min_w_0()
                            .truncate()
                            .text_size(px(TYPE_BODY_S))
                            .text_color(tokens.text_secondary)
                            .child(rec.subject.clone()),
                    )
                    .child(
                        div()
                            .min_w_0()
                            .truncate()
                            .text_size(px(TYPE_DETAIL))
                            .text_color(tokens.text_muted)
                            .child(format!(
                                "{} · {} · {}",
                                rec.evidence, rec.account_label, rec.date_label
                            )),
                    ),
            )
            .when_some(rec.formatted_amount.as_ref(), |el, amt| {
                el.child(
                    div()
                        .flex_shrink_0()
                        .text_size(px(TYPE_TITLE_S))
                        .font_weight(WEIGHT_BOLD)
                        .text_color(if rec.failed_charge {
                            tokens.negative
                        } else {
                            tokens.text_primary
                        })
                        .child(amt.clone()),
                )
            });

        row_shell(("catchup-fin", idx), tokens).child(jump).child(
            row_bond(tokens)
                .flex_shrink_0()
                .child(action_btn(
                    ("fin-rev", idx),
                    tokens,
                    ButtonTone::Quiet,
                    Some(IconName::Check),
                    Some(if rec.reviewed { "Reviewed" } else { "Review" }),
                    None,
                    rec.reviewed,
                    move |_, cx| {
                        sh_rev.update(cx, |s, cx| {
                            s.toggle_paper_trail_reviewed(&key_rev);
                            cx.notify();
                        });
                    },
                ))
                .child(action_btn(
                    ("fin-paid", idx),
                    tokens,
                    ButtonTone::Quiet,
                    Some(IconName::ShieldCheck),
                    Some(if rec.paid { "Paid" } else { "Mark paid" }),
                    None,
                    rec.paid,
                    move |_, cx| {
                        sh_paid.update(cx, |s, cx| {
                            s.toggle_paper_trail_paid(&key_paid);
                            cx.notify();
                        });
                    },
                )),
        )
    }
}

impl Render for CatchUpView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let store = self.store.read(cx);
        let tokens = S2Tokens::from_prefs(window, store.prefs());
        let Some(snap) = self.snapshot.as_ref() else {
            return surface(&tokens, SurfaceLayer::Layer2)
                .size_full()
                .p(px(SP_24))
                .text_color(tokens.text_secondary)
                .child("Preparing Catch-up…");
        };
        let active_scope = match store.active_account_id() {
            None => "All Accounts".to_owned(),
            Some(id) => store
                .accounts()
                .iter()
                .find(|a| a.id == id)
                .map(|a| format!("{} · {}", a.label, a.email))
                .unwrap_or_else(|| "All Accounts".to_owned()),
        };
        let owner_default = store
            .accounts()
            .first()
            .filter(|a| !a.label.trim().is_empty())
            .map(|a| a.label.clone())
            .unwrap_or_else(|| "Owner".to_owned());

        let view = cx.entity();
        let header = div()
            .w_full()
            .px(px(SP_24))
            .py(px(SP_16))
            .flex()
            .flex_row()
            .items_center()
            .justify_between()
            .gap(px(SP_12))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(2.0))
                    .child(
                        div()
                            .text_size(px(TYPE_DETAIL))
                            .text_color(tokens.text_muted)
                            .child(format!("{} · {}", snap.date_heading, active_scope)),
                    )
                    .child(
                        div()
                            .text_size(px(TYPE_HEADING))
                            .font_weight(WEIGHT_BOLD)
                            .text_color(tokens.text_primary)
                            .child("Catch-up"),
                    ),
            )
            .child(
                row_peer(&tokens)
                    .child({
                        let v = view.clone();
                        action_btn(
                            "catchup-show-resolved",
                            &tokens,
                            ButtonTone::Quiet,
                            Some(IconName::Check),
                            Some(if self.show_resolved {
                                "Hide resolved"
                            } else {
                                "Show resolved"
                            }),
                            None,
                            self.show_resolved,
                            move |_, cx| {
                                v.update(cx, |this, cx| {
                                    this.show_resolved = !this.show_resolved;
                                    cx.notify();
                                });
                            },
                        )
                    })
                    .child({
                        let v = view.clone();
                        action_btn(
                            "catchup-all-mail",
                            &tokens,
                            ButtonTone::Secondary,
                            Some(IconName::Inbox),
                            Some("All mail"),
                            None,
                            false,
                            move |_, cx| v.update(cx, |_, cx| cx.emit(CatchUpEvent::Close)),
                        )
                    }),
            );

        let mut page = div()
            .w_full()
            .max_w(px(940.0))
            .mx_auto()
            .px(px(SP_24))
            .pb(px(SP_24))
            .flex()
            .flex_col()
            .gap(px(SP_8))
            .child(self.render_kpi_strip(&tokens, snap, &view))
            .child(
                row_bond(&tokens)
                    .pb(px(SP_6))
                    .child(icons::icon(IconName::EyeOff, 13.0, tokens.text_muted))
                    .child(
                        div()
                            .text_size(px(TYPE_DETAIL))
                            .text_color(tokens.text_muted)
                            .child("Reviewing Catch-up leaves unread messages untouched until you open them."),
                    ),
            );

        let mut any_rendered = false;
        let mut shown = std::collections::HashSet::new();
        let mut has_more = false;
        for (filter, title, prefix, items) in [
            (
                CatchUpFilter::All,
                "Needs a decision",
                "cu-dec",
                &snap.needs_decision,
            ),
            (
                CatchUpFilter::OweReply,
                "Owe reply",
                "cu-owe",
                &snap.owe_reply,
            ),
            (
                CatchUpFilter::Waiting,
                "Waiting on others",
                "cu-wait",
                &snap.waiting,
            ),
            (
                CatchUpFilter::Deadlines,
                "Upcoming deadlines",
                "cu-due",
                &snap.deadlines,
            ),
        ] {
            if self.filter != CatchUpFilter::All && self.filter != filter {
                continue;
            }
            let visible = items
                .iter()
                .filter(|i| (self.show_resolved || !i.resolved) && shown.insert(&i.thread_id));
            for (idx, item) in visible.enumerate() {
                if idx == self.page_size {
                    has_more = true;
                    break;
                }
                if idx == 0 {
                    any_rendered = true;
                    page = page
                        .child(div().pt(px(SP_8)).child(section_header(&tokens, title)))
                        .child(hairline_h(&tokens));
                }
                page = page.child(self.render_task_row(
                    prefix,
                    idx,
                    item,
                    &tokens,
                    &owner_default,
                    &view,
                ));
            }
        }

        if matches!(self.filter, CatchUpFilter::All | CatchUpFilter::Finance)
            && !snap.finance_records.is_empty()
        {
            any_rendered = true;
            let (v_grp, v_pt) = (view.clone(), view.clone());
            page = page
                .child(
                    div()
                        .pt(px(SP_12))
                        .flex()
                        .flex_row()
                        .items_center()
                        .justify_between()
                        .gap(px(SP_8))
                        .child(section_header(&tokens, "Paper Trail · Finance"))
                        .child(
                            row_bond(&tokens)
                                .child(action_btn(
                                    "fin-group-toggle",
                                    &tokens,
                                    ButtonTone::Quiet,
                                    Some(IconName::ListFilter),
                                    Some(if self.group_finance_by_vendor {
                                        "Grouped: Vendor / Month"
                                    } else {
                                        "View: Timeline"
                                    }),
                                    None,
                                    self.group_finance_by_vendor,
                                    move |_, cx| {
                                        v_grp.update(cx, |this, cx| {
                                            this.group_finance_by_vendor =
                                                !this.group_finance_by_vendor;
                                            cx.notify();
                                        });
                                    },
                                ))
                                .child(action_btn(
                                    "fin-open-folder",
                                    &tokens,
                                    ButtonTone::Quiet,
                                    Some(IconName::FileText),
                                    Some("Open Paper Trail"),
                                    None,
                                    false,
                                    move |_, cx| {
                                        v_pt.update(cx, |_, cx| {
                                            cx.emit(CatchUpEvent::OpenFolder(
                                                FolderKind::PaperTrail,
                                            ))
                                        });
                                    },
                                )),
                        ),
                )
                .child(hairline_h(&tokens));

            if self.group_finance_by_vendor && self.filter == CatchUpFilter::Finance {
                let mut row_idx = 0usize;
                for group in &snap.finance_groups {
                    if row_idx >= self.page_size {
                        has_more = true;
                        break;
                    }
                    let totals_str = group
                        .currency_totals
                        .iter()
                        .map(|c| c.formatted.as_str())
                        .collect::<Vec<_>>()
                        .join(" · ");
                    page = page.child(
                        div()
                            .w_full()
                            .px(px(SP_8))
                            .py(px(SP_6))
                            .bg(tokens.surface(SurfaceLayer::Layer1))
                            .border_b_1()
                            .border_color(tokens.border)
                            .flex()
                            .flex_row()
                            .items_center()
                            .justify_between()
                            .child(
                                div()
                                    .text_size(px(TYPE_DETAIL))
                                    .font_weight(WEIGHT_BOLD)
                                    .text_color(tokens.text_secondary)
                                    .child(format!("{} · {}", group.vendor, group.month_label)),
                            )
                            .when(!totals_str.is_empty(), |el| {
                                el.child(
                                    div()
                                        .text_size(px(TYPE_DETAIL))
                                        .font_weight(WEIGHT_BOLD)
                                        .text_color(tokens.text_primary)
                                        .child(totals_str),
                                )
                            }),
                    );
                    for rec in &group.records {
                        if row_idx >= self.page_size {
                            has_more = true;
                            break;
                        }
                        page = page.child(self.render_finance_row(row_idx, rec, &tokens, &view));
                        row_idx += 1;
                    }
                }
            } else {
                let limit = self.page_size;
                has_more |= snap.finance_records.len() > limit;
                for (idx, rec) in snap.finance_records.iter().take(limit).enumerate() {
                    page = page.child(self.render_finance_row(idx, rec, &tokens, &view));
                }
            }

            if !snap.currency_totals.is_empty() {
                let mut chips = row_bond(&tokens).flex_wrap();
                for ct in &snap.currency_totals {
                    chips = chips.child(pill_tag(
                        &tokens,
                        tokens.gray_100,
                        tokens.text_primary,
                        format!("{} {} ({})", ct.currency, ct.formatted, ct.count),
                    ));
                }
                page = page.child(
                    div().pt(px(SP_6)).child(
                        div()
                            .w_full()
                            .px(px(SP_12))
                            .py(px(SP_8))
                            .rounded(px(tokens.radius_md()))
                            .bg(tokens.surface(SurfaceLayer::Layer1))
                            .border_1()
                            .border_color(tokens.border)
                            .flex()
                            .flex_row()
                            .flex_wrap()
                            .items_center()
                            .justify_between()
                            .gap(px(SP_8))
                            .child(
                                div()
                                    .text_size(px(TYPE_DETAIL))
                                    .text_color(tokens.text_muted)
                                    .child(if snap.currency_totals.len() > 1 {
                                        "Totals shown per currency (duplicates excluded)"
                                    } else {
                                        "Indexed subtotal (duplicates excluded)"
                                    }),
                            )
                            .child(chips),
                    ),
                );
            }
        }

        if self.filter == CatchUpFilter::All && !snap.review_queue.is_empty() {
            any_rendered = true;
            page = page
                .child(div().pt(px(SP_12)).child(section_header(
                    &tokens,
                    &format!("Review Queue ({})", snap.review_queue.len()),
                )))
                .child(hairline_h(&tokens));
            has_more |= snap.review_queue.len() > self.page_size;
            for (idx, ad) in snap.review_queue.iter().take(self.page_size).enumerate() {
                let (id, v) = (ad.id.clone(), view.clone());
                let title = if !ad.subject.trim().is_empty() {
                    ad.subject.trim().to_owned()
                } else if ad.mass_recipient_count > 0 {
                    format!("Mass send ({} recipients)", ad.mass_recipient_count)
                } else {
                    format!("Draft to {}", ad.to.trim())
                };
                page = page.child(
                    row_shell(("cu-review", idx), &tokens)
                        .justify_between()
                        .cursor_pointer()
                        .on_click(move |_, _, cx| {
                            v.update(cx, |_, cx| {
                                cx.emit(CatchUpEvent::OpenAgentDraft(id.clone()))
                            })
                        })
                        .child(
                            row_bond(&tokens)
                                .min_w_0()
                                .child(icons::icon(IconName::Sparkles, 14.0, tokens.accent))
                                .child(
                                    div()
                                        .min_w_0()
                                        .truncate()
                                        .text_size(px(TYPE_TITLE_S))
                                        .font_weight(WEIGHT_MEDIUM)
                                        .text_color(tokens.text_primary)
                                        .child(title),
                                ),
                        )
                        .child(
                            div()
                                .flex_shrink_0()
                                .text_size(px(TYPE_DETAIL))
                                .text_color(tokens.text_muted)
                                .child(ad.to.clone()),
                        ),
                );
            }
        }

        if self.filter == CatchUpFilter::All && snap.active_subscriptions_count > 0 {
            let (v_sub, hover_bg) = (view.clone(), tokens.hover_bg);
            page = page.child(
                div()
                    .id("cu-cleanup-subs")
                    .mt(px(SP_12))
                    .w_full()
                    .px(px(SP_12))
                    .py(px(SP_8))
                    .rounded(px(tokens.radius_container()))
                    .bg(tokens.surface(SurfaceLayer::Layer1))
                    .border_1()
                    .border_color(tokens.border)
                    .flex()
                    .flex_row()
                    .items_center()
                    .justify_between()
                    .cursor_pointer()
                    .hover(move |s| s.bg(hover_bg))
                    .on_click(move |_, _, cx| {
                        v_sub.update(cx, |_, cx| cx.emit(CatchUpEvent::OpenSubscriptions))
                    })
                    .child(
                        row_bond(&tokens)
                            .child(icons::icon(IconName::Bell, 14.0, tokens.text_secondary))
                            .child(
                                div()
                                    .text_size(px(TYPE_BODY_S))
                                    .text_color(tokens.text_primary)
                                    .child(format!(
                                        "Inbox cleanup · {} active subscriptions",
                                        snap.active_subscriptions_count
                                    )),
                            ),
                    )
                    .child(icons::icon(IconName::ChevronRight, 14.0, tokens.text_muted)),
            );
        }

        if has_more {
            page = page.child(
                kit_btn(
                    "catchup-more",
                    ButtonTone::Secondary,
                    None,
                    Some("Show more"),
                    None,
                )
                .on_click(cx.listener(|this, _, _, cx| {
                    this.page_size += 24;
                    cx.notify();
                })),
            );
        }
        if !any_rendered {
            page = page.child(div().py(px(SP_24)).child(empty_state(
                &tokens,
                IconName::ShieldCheck,
                "All caught up",
                "No open replies, waiting commitments, or unpaid financial documents in this view.",
            )));
        }

        surface(&tokens, SurfaceLayer::Layer2)
            .size_full()
            .flex()
            .flex_col()
            .child(header)
            .child(hairline_h(&tokens))
            .child(
                div()
                    .id("catchup-scroll")
                    .flex_1()
                    .min_h_0()
                    .overflow_y_scroll()
                    .child(page),
            )
    }
}
