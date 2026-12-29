//! Spectrum 2 collapsible left navigation rail (`Layer1`) with stable account
//! identity, split New/Mass Mail trigger, Catch-up starting point, and a
//! single collapsed Review Queue inside the Workspace section.

use gpui_kit::assets::IconName;
use gpui_kit::component::menu::{DropdownMenu as _, PopupMenuItem};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    App, Context, Entity, EventEmitter, InteractiveElement as _, IntoElement, ParentElement as _,
    Render, StatefulInteractiveElement as _, Styled as _, Subscription, Window, div, px,
};

use crate::store::{FolderKind, FolderSummary, MailStore};
use crate::ui::atoms::{
    hairline_h, kit_btn, nav_item, pill_tag, row_bond, section_header, surface,
};
use crate::ui::icons;
use crate::ui::tokens::{
    ButtonTone, S2Tokens, SurfaceLayer, TYPE_DETAIL, TYPE_TITLE_M, WEIGHT_BOLD,
};

/// Events emitted from the navigation rail to [`WorkspaceView`].
#[derive(Clone, Debug)]
pub enum NavEvent {
    Compose,
    OpenCatchUp,
    #[allow(dead_code)]
    OpenAgentDraft(String),
    OpenAgentDraftQueue,
    MassMail,
    FolderSelected,
    OpenFiles,
    OpenSubscriptions,
    OpenSettings,
    OpenAddAccount,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum ActiveTool {
    None,
    CatchUp,
    Files,
    Subscriptions,
}

pub struct NavRailView {
    store: Entity<MailStore>,
    active_tool: ActiveTool,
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
            active_tool: ActiveTool::None,
            labels_expanded: false,
            _obs: obs,
        }
    }

    fn set_tool(&mut self, tool: ActiveTool, active: bool, cx: &mut Context<Self>) {
        let next = if active {
            tool
        } else if self.active_tool == tool {
            ActiveTool::None
        } else {
            self.active_tool
        };
        if self.active_tool != next {
            self.active_tool = next;
            cx.notify();
        }
    }

    pub fn set_catch_up_active(&mut self, active: bool, cx: &mut Context<Self>) {
        self.set_tool(ActiveTool::CatchUp, active, cx);
    }

    pub fn set_subscriptions_active(&mut self, active: bool, cx: &mut Context<Self>) {
        self.set_tool(ActiveTool::Subscriptions, active, cx);
    }

    pub fn set_files_active(&mut self, active: bool, cx: &mut Context<Self>) {
        self.set_tool(ActiveTool::Files, active, cx);
    }
}

fn switch_account(store: &Entity<MailStore>, id: Option<String>, quiet: bool, cx: &mut App) {
    store.update(cx, |s, cx| {
        if quiet {
            s.select_account_quiet(id);
        } else {
            s.select_account(id);
        }
        cx.notify();
    });
}

impl Render for NavRailView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let store = self.store.read(cx);
        let prefs = store.prefs().clone();
        let collapsed = prefs.nav_collapsed
            || f32::from(window.viewport_size().width)
                < super::workspace::NAV_AUTO_COLLAPSE_BREAKPOINT_PX;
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
        let agent_draft_count = store.agent_drafts().len();
        let is_demo = store.is_demo();
        let quiet_switch = self.active_tool == ActiveTool::CatchUp;

        let store_handle = self.store.clone();
        let rail = cx.entity();

        let (account_name, account_subtitle, account_tip) = match &active_account {
            None => {
                let total: usize = accounts.iter().map(|a| a.unread).sum();
                let name = if total > 0 {
                    format!("All Accounts ({total})")
                } else {
                    "All Accounts".to_owned()
                };
                let sub = match accounts.len() {
                    0 => "No accounts".to_owned(),
                    1 => accounts[0].email.clone(),
                    n => format!("{n} accounts"),
                };
                (name.clone(), sub.clone(), format!("{name} · {sub}"))
            }
            Some(id) => accounts
                .iter()
                .find(|a| &a.id == id)
                .map(|a| {
                    let base = if a.label.trim().is_empty() {
                        &a.email
                    } else {
                        &a.label
                    };
                    let title = if a.unread > 0 {
                        format!("{base} ({})", a.unread)
                    } else {
                        base.to_owned()
                    };
                    (title, a.email.clone(), format!("{base} · {}", a.email))
                })
                .unwrap_or_else(|| {
                    (
                        "All Accounts".to_owned(),
                        String::new(),
                        "Switch account".to_owned(),
                    )
                }),
        };

        let pad_h = if collapsed {
            tokens.gap_bond()
        } else {
            tokens.pad_x()
        };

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
            .when(!collapsed, |el| {
                el.justify_between().child(
                    row_bond(&tokens)
                        .flex_1()
                        .min_w_0()
                        .overflow_hidden()
                        .child(div().flex_shrink_0().child(icons::icon(
                            IconName::Mail,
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
                            IconName::PanelLeftOpen
                        } else {
                            IconName::PanelLeftClose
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

        let account_row = {
            let accounts_menu = accounts.clone();
            let active_menu = active_account.clone();
            let sh_menu = store_handle.clone();
            let rail_add = rail.clone();
            let trigger = kit_btn(
                if collapsed {
                    "account-picker-collapsed"
                } else {
                    "account-picker"
                },
                ButtonTone::Quiet,
                Some(IconName::User),
                (!collapsed).then_some(account_name.as_str()),
                Some(&account_tip),
            )
            .w_full()
            .when(!collapsed, |b| b.dropdown_caret(true));

            div()
                .w_full()
                .min_w_0()
                .overflow_hidden()
                .px(px(pad_h))
                .pb(px(tokens.gap_peer()))
                .flex()
                .flex_col()
                .gap(px(2.0))
                .child(trigger.dropdown_menu(move |mut menu, _, _| {
                    let sh_all = sh_menu.clone();
                    menu = menu.item(
                        PopupMenuItem::new("All Accounts")
                            .icon(IconName::Inbox)
                            .checked(active_menu.is_none())
                            .on_click(move |_, _, cx| {
                                switch_account(&sh_all, None, quiet_switch, cx)
                            }),
                    );
                    for acct in &accounts_menu {
                        let id = acct.id.clone();
                        let selected = active_menu.as_deref() == Some(acct.id.as_str());
                        let sh_a = sh_menu.clone();
                        let base = if acct.label.is_empty()
                            || acct.label.eq_ignore_ascii_case(&acct.email)
                        {
                            acct.email.clone()
                        } else {
                            format!("{} · {}", acct.label, acct.email)
                        };
                        let label = if acct.unread > 0 {
                            format!("{base} ({})", acct.unread)
                        } else {
                            base
                        };
                        menu = menu.item(PopupMenuItem::new(label).checked(selected).on_click(
                            move |_, _, cx| {
                                switch_account(&sh_a, Some(id.clone()), quiet_switch, cx)
                            },
                        ));
                    }
                    let r_add = rail_add.clone();
                    menu.separator().item(
                        PopupMenuItem::new("Add Account…")
                            .icon(IconName::SquarePen)
                            .on_click(move |_, _, cx| {
                                r_add.update(cx, |_, cx| cx.emit(NavEvent::OpenAddAccount));
                            }),
                    )
                }))
                .when(!collapsed && !account_subtitle.is_empty(), |el| {
                    el.child(
                        div()
                            .w_full()
                            .min_w_0()
                            .px(px(tokens.gap_peer()))
                            .truncate()
                            .text_size(px(tokens.text(TYPE_DETAIL)))
                            .text_color(tokens.text_muted)
                            .child(account_subtitle),
                    )
                })
        };

        let compose_row = {
            let (r_new, r_c, r_m) = (rail.clone(), rail.clone(), rail.clone());
            let btn_h = (32.0 * tokens.scale()).round();
            div()
                .w_full()
                .min_w_0()
                .px(px(pad_h))
                .pb(px(tokens.gap_peer()))
                .flex()
                .flex_row()
                .items_center()
                .gap(px(tokens.gap_bond()))
                .child(
                    div().flex_1().min_w_0().child(
                        kit_btn(
                            "nav-compose-cta",
                            ButtonTone::Accent,
                            Some(IconName::SquarePen),
                            (!collapsed).then_some("New"),
                            Some("New message (C)"),
                        )
                        .w_full()
                        .h(px(btn_h))
                        .on_click(move |_, _, cx| {
                            r_new.update(cx, |_, cx| cx.emit(NavEvent::Compose))
                        }),
                    ),
                )
                .when(!collapsed, |el| {
                    el.child(
                        div().flex_shrink_0().child(
                            kit_btn(
                                "nav-new-menu",
                                ButtonTone::Secondary,
                                Some(IconName::ChevronDown),
                                None,
                                Some("More compose actions"),
                            )
                            .h(px(btn_h))
                            .dropdown_menu(move |menu, _, _| {
                                let (rc, rm) = (r_c.clone(), r_m.clone());
                                menu.item(
                                    PopupMenuItem::new("New message")
                                        .icon(IconName::SquarePen)
                                        .on_click(move |_, _, cx| {
                                            rc.update(cx, |_, cx| cx.emit(NavEvent::Compose))
                                        }),
                                )
                                .item(
                                    PopupMenuItem::new("Mass Mail…")
                                        .icon(IconName::Send)
                                        .on_click(move |_, _, cx| {
                                            rm.update(cx, |_, cx| cx.emit(NavEvent::MassMail))
                                        }),
                                )
                            }),
                        ),
                    )
                })
        };

        let tool_item = |id: &'static str,
                         icon: IconName,
                         label: &str,
                         count: usize,
                         tool: ActiveTool,
                         ev: NavEvent| {
            let r = rail.clone();
            nav_item(
                id,
                &tokens,
                icon,
                label,
                count,
                tool != ActiveTool::None && self.active_tool == tool,
                collapsed,
                move |_, cx| {
                    let ev = ev.clone();
                    r.update(cx, |this, cx| {
                        if tool != ActiveTool::None {
                            this.active_tool = tool;
                        }
                        cx.emit(ev);
                        cx.notify();
                    });
                },
            )
        };

        let mut folder_col = div()
            .id("nav-folders-scroll")
            .w_full()
            .min_w_0()
            .flex_1()
            .min_h_0()
            .overflow_y_scroll()
            .px(px(pad_h))
            .py(px(tokens.gap_bond()))
            .flex()
            .flex_col()
            .gap(px(2.0))
            .child(tool_item(
                "nav-catch-up",
                IconName::LayoutDashboard,
                "Catch-up",
                0,
                ActiveTool::CatchUp,
                NavEvent::OpenCatchUp,
            ));

        if !collapsed {
            folder_col = folder_col.child(section_header(&tokens, "Mailboxes"));
        }

        let (core_folders, custom_folders): (Vec<_>, Vec<_>) = folders
            .iter()
            .enumerate()
            .partition(|(_, f)| !matches!(f.kind, FolderKind::Custom(_)));

        let in_tool = self.active_tool != ActiveTool::None;
        let build_folder_item = |idx: usize, folder: &FolderSummary| {
            let kind = folder.kind.clone();
            let sh_f = store_handle.clone();
            let r_f = rail.clone();
            nav_item(
                ("nav-folder", idx),
                &tokens,
                icons::folder_icon(&kind),
                &folder.name,
                folder.unread,
                !in_tool && active_folder == kind,
                collapsed,
                move |_, cx| {
                    sh_f.update(cx, |s, cx| {
                        s.select_folder(kind.clone());
                        cx.notify();
                    });
                    r_f.update(cx, |this, cx| {
                        this.active_tool = ActiveTool::None;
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
            folder_col = folder_col
                .child(div().py(px(tokens.gap_peer())).child(hairline_h(&tokens)))
                .child(
                    kit_btn(
                        "nav-labels-toggle",
                        ButtonTone::Quiet,
                        Some(if self.labels_expanded {
                            IconName::ChevronDown
                        } else {
                            IconName::ChevronRight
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

        folder_col = folder_col.child(div().py(px(tokens.gap_peer())).child(hairline_h(&tokens)));
        if !collapsed {
            folder_col = folder_col.child(section_header(&tokens, "Workspace"));
        }
        if agent_draft_count > 0 {
            folder_col = folder_col.child(tool_item(
                "review-queue",
                IconName::Sparkles,
                "Review Queue",
                agent_draft_count,
                ActiveTool::None,
                NavEvent::OpenAgentDraftQueue,
            ));
        }
        folder_col = folder_col
            .child(tool_item(
                "nav-files",
                IconName::Paperclip,
                "Files",
                0,
                ActiveTool::Files,
                NavEvent::OpenFiles,
            ))
            .child(tool_item(
                "nav-subscriptions",
                IconName::Bell,
                "Subscriptions",
                sub_count,
                ActiveTool::Subscriptions,
                NavEvent::OpenSubscriptions,
            ));

        let footer = div()
            .w_full()
            .min_w_0()
            .px(px(pad_h))
            .py(px(tokens.gap_peer()))
            .child({
                let r_set = rail.clone();
                kit_btn(
                    "nav-settings",
                    ButtonTone::Quiet,
                    Some(IconName::Settings),
                    (!collapsed).then_some("Settings"),
                    Some("Settings (Ctrl+,)"),
                )
                .w_full()
                .on_click(move |_, _, cx| r_set.update(cx, |_, cx| cx.emit(NavEvent::OpenSettings)))
            });

        surface(&tokens, SurfaceLayer::Layer1)
            .w_full()
            .h_full()
            .min_w_0()
            .overflow_hidden()
            .flex()
            .flex_col()
            .child(header)
            .child(account_row)
            .child(compose_row)
            .child(hairline_h(&tokens))
            .child(folder_col)
            .child(hairline_h(&tokens))
            .child(footer)
    }
}
