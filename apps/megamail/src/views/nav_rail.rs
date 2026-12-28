//! Spectrum 2 collapsible left navigation rail (`Layer1`) with idiomatic GPUI Kit
//! Account Switcher dropdown and tooltip-enabled controls.

use gpui_kit::component::menu::{DropdownMenu as _, PopupMenuItem};
use gpui_kit::component::scroll::ScrollableElement as _;
use gpui_kit::component::{IconName, Selectable as _};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    Context, Entity, EventEmitter, InteractiveElement as _, IntoElement, ParentElement as _,
    Render, StatefulInteractiveElement as _, Styled as _, Subscription, Window, div, px,
};

use crate::store::{FolderKind, FolderSummary, MailStore};
use crate::ui::atoms::{
    hairline_h, kit_btn, nav_item, pill_tag, row_bond, section_header, surface,
};
use crate::ui::icons;
use crate::ui::tokens::{ButtonTone, S2Tokens, SurfaceLayer, TYPE_TITLE_M, WEIGHT_BOLD};

/// Events emitted from the navigation rail to [`WorkspaceView`].
#[derive(Clone, Debug)]
pub enum NavEvent {
    Compose,
    OpenAgentDraft(String),
    OpenAgentDraftQueue,
    MassMail,
    FolderSelected,
    OpenFiles,
    OpenSubscriptions,
    OpenSettings,
    OpenAddAccount,
}

pub struct NavRailView {
    store: Entity<MailStore>,
    subscriptions_active: bool,
    files_active: bool,
    labels_expanded: bool,
    _obs: Subscription,
}

impl EventEmitter<NavEvent> for NavRailView {}

impl NavRailView {
    pub fn new(store: Entity<MailStore>, cx: &mut Context<Self>) -> Self {
        let revision = |s: &MailStore| (s.list_version(), s.prefs_version(), s.nav_version());
        let mut previous = revision(store.read(cx));
        let obs = cx.observe(&store, move |_, store, cx| {
            let next = revision(store.read(cx));
            if previous != next {
                previous = next;
                cx.notify();
            }
        });
        Self {
            store,
            subscriptions_active: false,
            files_active: false,
            labels_expanded: false,
            _obs: obs,
        }
    }

    pub fn set_subscriptions_active(&mut self, active: bool, cx: &mut Context<Self>) {
        if self.subscriptions_active != active {
            self.subscriptions_active = active;
            if active {
                self.files_active = false;
            }
            cx.notify();
        }
    }

    pub fn set_files_active(&mut self, active: bool, cx: &mut Context<Self>) {
        if self.files_active != active {
            self.files_active = active;
            if active {
                self.subscriptions_active = false;
            }
            cx.notify();
        }
    }
}

fn folder_icon(kind: &FolderKind) -> IconName {
    match kind {
        FolderKind::Inbox => icons::inbox(),
        FolderKind::Important => icons::sparkles(),
        FolderKind::PaperTrail => icons::file_text(),
        FolderKind::Starred => icons::star(),
        FolderKind::Snoozed => icons::clock(),
        FolderKind::Sent => icons::send(),
        FolderKind::Drafts => icons::file_text(),
        FolderKind::AllMail => icons::folder_open(),
        FolderKind::Archive => icons::archive(),
        FolderKind::Spam => icons::shield_alert(),
        FolderKind::Trash => icons::trash(),
        FolderKind::Custom(_) => icons::folder(),
    }
}

impl Render for NavRailView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let store = self.store.read(cx);
        let prefs = store.prefs().clone();
        let collapsed = prefs.nav_collapsed || f32::from(window.viewport_size().width) < 860.0;
        let tokens = S2Tokens::from_prefs(window, &prefs);
        let accounts = store.accounts().to_vec();
        let active_account = store.active_account_id().map(str::to_owned);
        let folders = store.folders().to_vec();
        let active_folder = store.active_folder().clone();
        let sub_count = store
            .subscriptions()
            .iter()
            .filter(|s| !s.unsubscribed)
            .count();
        let agent_drafts: Vec<_> = store.agent_draft_summaries();
        let is_demo = store.is_demo();

        let store_handle = self.store.clone();
        let rail = cx.entity();

        let active_account_label = match &active_account {
            None => {
                let total_unread: usize = accounts.iter().map(|a| a.unread).sum();
                if total_unread > 0 {
                    format!("All Accounts ({total_unread})")
                } else {
                    "All Accounts".to_owned()
                }
            }
            Some(id) => accounts
                .iter()
                .find(|a| &a.id == id)
                .map(|a| {
                    if a.unread > 0 {
                        format!("{} ({})", a.label, a.unread)
                    } else {
                        a.label.clone()
                    }
                })
                .unwrap_or_else(|| "All Accounts".to_owned()),
        };

        let pad_h = if collapsed {
            tokens.gap_bond()
        } else {
            tokens.pad_x()
        };

        // Top header: brand mark + collapse toggle (intrinsic narrow/collapsed safety)
        let header = div()
            .w_full()
            .min_w_0()
            .h(px(tokens.toolbar_height()))
            .px(px(pad_h))
            .flex()
            .flex_row()
            .items_center()
            .gap(px(tokens.gap_bond()))
            .when(collapsed, |el| el.justify_center())
            .when(!collapsed, |el| el.justify_between())
            .when(!collapsed, |el| {
                el.child(
                    row_bond(&tokens)
                        .flex_1()
                        .min_w_0()
                        .overflow_hidden()
                        .child(div().flex_shrink_0().child(icons::icon(
                            icons::mail(),
                            (16.0 * tokens.scale()).round(),
                            tokens.text_primary,
                        )))
                        .child(
                            div()
                                .min_w_0()
                                .truncate()
                                .text_size(px(tokens.text(TYPE_TITLE_M)))
                                .font_weight(WEIGHT_BOLD)
                                .text_color(tokens.text_primary)
                                .child("MegaMail"),
                        )
                        .when(is_demo, |b| {
                            b.child(pill_tag(
                                &tokens,
                                tokens.gray_100,
                                tokens.text_muted,
                                "Demo",
                            ))
                        }),
                )
            })
            .child({
                let sh = store_handle.clone();
                let tip = if collapsed {
                    "Expand sidebar (Ctrl+B)"
                } else {
                    "Collapse sidebar (Ctrl+B)"
                };
                div().flex_shrink_0().child(
                    kit_btn(
                        "nav-collapse-toggle",
                        ButtonTone::Quiet,
                        Some(if collapsed {
                            icons::panel_left_open()
                        } else {
                            icons::panel_left_close()
                        }),
                        None,
                        Some(tip),
                    )
                    .on_click(move |_, _, cx| {
                        sh.update(cx, |s, cx| {
                            s.toggle_nav_collapsed();
                            cx.notify();
                        });
                    }),
                )
            });

        // Primary Compose CTA + Account Switcher grouped tightly (related action pair)
        let compose_row = div()
            .w_full()
            .min_w_0()
            .px(px(pad_h))
            .pb(px(tokens.gap_peer()))
            .child({
                let r = rail.clone();
                kit_btn(
                    "nav-compose-cta",
                    ButtonTone::Accent,
                    Some(icons::compose()),
                    if collapsed { None } else { Some("Compose") },
                    Some("Compose new message (C)"),
                )
                .w_full()
                .h(px((32.0 * tokens.scale()).round()))
                .on_click(move |_, _, cx| {
                    r.update(cx, |_, cx| cx.emit(NavEvent::Compose));
                })
            });

        // Idiomatic Account Switcher Dropdown (expanded label button or collapsed icon button)
        let account_row = {
            let accounts_menu = accounts.clone();
            let active_menu = active_account.clone();
            let sh_menu = store_handle.clone();
            let rail_add = rail.clone();

            let trigger = if collapsed {
                kit_btn(
                    "account-picker-collapsed",
                    ButtonTone::Quiet,
                    Some(icons::user()),
                    None,
                    Some(&format!("Account: {active_account_label}")),
                )
                .w_full()
            } else {
                kit_btn(
                    "account-picker",
                    ButtonTone::Secondary,
                    Some(icons::user()),
                    Some(&active_account_label),
                    Some("Switch email account"),
                )
                .w_full()
                .dropdown_caret(true)
            };

            div()
                .w_full()
                .min_w_0()
                .overflow_hidden()
                .px(px(pad_h))
                .pb(px(tokens.gap_peer()))
                .child(trigger.dropdown_menu(move |mut menu, _window, _cx| {
                    let sh_all = sh_menu.clone();
                    menu = menu.item(
                        PopupMenuItem::new("All Accounts")
                            .icon(icons::inbox())
                            .checked(active_menu.is_none())
                            .on_click(move |_, _, cx| {
                                sh_all.update(cx, |s, cx| {
                                    s.select_account(None);
                                    cx.notify();
                                });
                            }),
                    );

                    for acct in &accounts_menu {
                        let id = acct.id.clone();
                        let selected = active_menu.as_deref() == Some(acct.id.as_str());
                        let sh_a = sh_menu.clone();
                        let base_label = if acct.label.is_empty()
                            || acct.label.eq_ignore_ascii_case(&acct.email)
                        {
                            acct.email.clone()
                        } else {
                            format!("{} · {}", acct.label, acct.email)
                        };
                        let item_label = if acct.unread > 0 {
                            format!("{base_label} ({})", acct.unread)
                        } else {
                            base_label
                        };
                        menu =
                            menu.item(PopupMenuItem::new(item_label).checked(selected).on_click(
                                move |_, _, cx| {
                                    sh_a.update(cx, |s, cx| {
                                        s.select_account(Some(id.clone()));
                                        cx.notify();
                                    });
                                },
                            ));
                    }

                    let r_add = rail_add.clone();
                    menu.separator().item(
                        PopupMenuItem::new("Add Account…")
                            .icon(icons::compose())
                            .on_click(move |_, _, cx| {
                                r_add.update(cx, |_, cx| cx.emit(NavEvent::OpenAddAccount));
                            }),
                    )
                }))
        };

        // Core folders list (scrolls independently so Manage + Settings always fit)
        let mut folder_col = div()
            .id("nav-folders-scroll")
            .w_full()
            .min_w_0()
            .flex_1()
            .min_h_0()
            .overflow_y_scroll()
            .px(px(pad_h))
            .flex()
            .flex_col()
            .gap(px(2.0));

        if !collapsed {
            folder_col = folder_col.child(section_header(&tokens, "Mailboxes"));
        }

        let (core_folders, custom_folders): (Vec<_>, Vec<_>) = folders
            .iter()
            .enumerate()
            .partition(|(_, f)| !matches!(f.kind, FolderKind::Custom(_)));

        let selected_any_tool = self.subscriptions_active || self.files_active;
        let build_folder_item = |idx: usize, folder: &FolderSummary| {
            let kind = folder.kind.clone();
            let selected = !selected_any_tool && active_folder == kind;
            let sh_f = store_handle.clone();
            let r_f = rail.clone();
            nav_item(
                ("nav-folder", idx),
                &tokens,
                folder_icon(&kind),
                &folder.name,
                folder.unread,
                selected,
                collapsed,
                move |_, cx| {
                    sh_f.update(cx, |s, cx| {
                        s.select_folder(kind.clone());
                        cx.notify();
                    });
                    r_f.update(cx, |this, cx| {
                        this.subscriptions_active = false;
                        this.files_active = false;
                        cx.emit(NavEvent::FolderSelected);
                    });
                },
            )
        };

        for (idx, folder) in core_folders {
            folder_col = folder_col.child(build_folder_item(idx, folder));
        }

        if !custom_folders.is_empty() && !collapsed {
            let r_toggle = rail.clone();
            let labels_title = format!("Labels ({})", custom_folders.len());
            folder_col =
                folder_col.child(div().py(px(tokens.gap_peer())).child(hairline_h(&tokens)));
            folder_col = folder_col.child(
                kit_btn(
                    "nav-labels-toggle",
                    ButtonTone::Quiet,
                    Some(if self.labels_expanded {
                        icons::chevron_down()
                    } else {
                        icons::chevron_right()
                    }),
                    Some(&labels_title),
                    Some("Show or hide custom labels"),
                )
                .w_full()
                .on_click(move |_, _, cx| {
                    r_toggle.update(cx, |this, cx| {
                        this.labels_expanded = !this.labels_expanded;
                        cx.notify();
                    });
                }),
            );
            if self.labels_expanded {
                for (idx, folder) in custom_folders {
                    folder_col = folder_col.child(build_folder_item(idx, folder));
                }
            }
        }

        // AI Agent Review Drafts section (appears automatically when `megamail mcp` stages drafts)
        if !agent_drafts.is_empty() {
            folder_col =
                folder_col.child(div().py(px(tokens.gap_peer())).child(hairline_h(&tokens)));
            let queue = rail.clone();
            let label = format!("Review Queue ({})", agent_drafts.len());
            folder_col = folder_col.child(
                kit_btn(
                    "review-queue",
                    ButtonTone::Secondary,
                    Some(icons::sparkles()),
                    (!collapsed).then_some(label.as_str()),
                    Some(&label),
                )
                .w_full()
                .on_click(move |_, _, cx| {
                    queue.update(cx, |_, cx| cx.emit(NavEvent::OpenAgentDraftQueue))
                }),
            );
            let mut draft_list = div()
                .id("agent-draft-list")
                .w_full()
                .max_h(px(220.))
                .flex_shrink_0()
                .flex()
                .flex_col();
            for (idx, ad) in agent_drafts.iter().enumerate() {
                let draft_id = ad.id.clone();
                let r_ad = rail.clone();
                let label = if !ad.subject.trim().is_empty() {
                    ad.subject.trim().to_owned()
                } else if ad.mass_recipient_count > 0 {
                    format!("Mass send ({})", ad.mass_recipient_count)
                } else if !ad.to.trim().is_empty() {
                    format!("To {}", ad.to.trim())
                } else {
                    "Agent review draft".to_owned()
                };
                let tip = if ad.note.trim().is_empty() {
                    format!("Review AI draft: {label}")
                } else {
                    format!("{label} — {}", ad.note.trim())
                };
                draft_list = draft_list.child(
                    kit_btn(
                        ("nav-agent-draft", idx),
                        ButtonTone::Secondary,
                        Some(icons::sparkles()),
                        if collapsed { None } else { Some(&label) },
                        Some(&tip),
                    )
                    .w_full()
                    .flex_shrink_0()
                    .on_click(move |_, _, cx| {
                        r_ad.update(cx, |_, cx| {
                            cx.emit(NavEvent::OpenAgentDraft(draft_id.clone()));
                        });
                    }),
                );
            }
            folder_col = folder_col.child(draft_list.overflow_y_scrollbar());
        }
        let mass = rail.clone();
        folder_col = folder_col.child(
            kit_btn(
                "nav-mass",
                ButtonTone::Secondary,
                Some(icons::send()),
                (!collapsed).then_some("Mass Mail"),
                Some("New mass mail"),
            )
            .w_full()
            .on_click(move |_, _, cx| mass.update(cx, |_, cx| cx.emit(NavEvent::MassMail))),
        );

        // Tools section: Files (Attachment Gallery) + Subscriptions (Mass Unsubscriber)
        folder_col = folder_col.child(div().py(px(tokens.gap_peer())).child(hairline_h(&tokens)));
        if !collapsed {
            folder_col = folder_col.child(section_header(&tokens, "Manage"));
        }
        let subs_label = if sub_count > 0 {
            format!("Subscriptions ({sub_count})")
        } else {
            "Subscriptions".to_owned()
        };
        let tool_specs: [(&str, IconName, &str, &str, bool, bool); 2] = [
            (
                "nav-files",
                icons::attachment(),
                "Files",
                "Browse attachments across all emails",
                self.files_active,
                true,
            ),
            (
                "nav-subscriptions",
                icons::bell(),
                &subs_label,
                "Manage newsletter subscriptions",
                self.subscriptions_active,
                false,
            ),
        ];
        for (id, icon, label, tip, active, is_files) in tool_specs {
            let r_tool = rail.clone();
            folder_col = folder_col.child(
                kit_btn(
                    id,
                    ButtonTone::Quiet,
                    Some(icon),
                    if collapsed { None } else { Some(label) },
                    Some(tip),
                )
                .w_full()
                .selected(active)
                .on_click(move |_, _, cx| {
                    r_tool.update(cx, |this, cx| {
                        this.files_active = is_files;
                        this.subscriptions_active = !is_files;
                        cx.emit(if is_files {
                            NavEvent::OpenFiles
                        } else {
                            NavEvent::OpenSubscriptions
                        });
                        cx.notify();
                    });
                }),
            );
        }

        // Bottom utility strip: Settings via idiomatic GPUI Kit Button with tooltip
        let footer = div()
            .w_full()
            .min_w_0()
            .px(px(pad_h))
            .py(px(tokens.gap_peer()))
            .flex()
            .flex_col()
            .gap(px(tokens.gap_bond()))
            .child({
                let r_set = rail.clone();
                kit_btn(
                    "nav-settings",
                    ButtonTone::Quiet,
                    Some(icons::settings()),
                    if collapsed { None } else { Some("Settings") },
                    Some("Settings (Ctrl+,)"),
                )
                .w_full()
                .on_click(move |_, _, cx| {
                    r_set.update(cx, |_, cx| cx.emit(NavEvent::OpenSettings));
                })
            });

        surface(&tokens, SurfaceLayer::Layer1)
            .w_full()
            .h_full()
            .min_w_0()
            .overflow_hidden()
            .flex()
            .flex_col()
            .child(header)
            .child(compose_row)
            .child(account_row)
            .child(hairline_h(&tokens))
            .child(folder_col)
            .child(hairline_h(&tokens))
            .child(footer)
    }
}
