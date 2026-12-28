//! Organized, date-grouped Spectrum 2 thread list (`Layer2`) backed by `v_virtual_list`
//! with Filter/Sort/Layout dropdowns, pill `TabBar` splits, real avatars, and row context menus.

use std::collections::{HashMap, HashSet};
use std::ops::Range;
use std::rc::Rc;
use std::sync::Arc;

use gpui_kit::component::button::Button;
use gpui_kit::component::input::{Input, InputEvent, InputState};
use gpui_kit::component::menu::{ContextMenuExt as _, DropdownMenu as _, PopupMenuItem};
use gpui_kit::component::tab::{Tab, TabBar};
use gpui_kit::component::{
    IconName, Selectable as _, Sizable as _, VirtualListScrollHandle, v_virtual_list,
};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    AnyElement, App, AppContext as _, Context, ElementId, Entity, EventEmitter,
    InteractiveElement as _, IntoElement, ParentElement as _, Pixels, Render, ScrollStrategy,
    SharedString, Size, StatefulInteractiveElement as _, Styled as _, Subscription, Window, div,
    px, size,
};

use crate::store::triage::{parse_date_range_bound, unix_now};
use crate::store::{
    ActionTarget, DmarcStatus, FilterMode, FolderKind, GroupMode, LayoutMode, MailAction,
    MailStore, SnoozePreset, SortMode, SplitKind, ThreadRow, TimeRange,
};
use crate::ui::atoms::{
    date_group_header, empty_state, hairline_h, hairline_v, kit_btn, pill_tag, row_bond, row_peer,
    sender_avatar, status_dot, surface, toolbar_bar,
};
use crate::ui::icons;
use crate::ui::tokens::{
    ButtonTone, RADIUS_MD, RADIUS_PILL, S2Tokens, SurfaceLayer, TYPE_BODY_S, TYPE_DETAIL,
    TYPE_TITLE_S, WEIGHT_BOLD, WEIGHT_MEDIUM, WEIGHT_REGULAR,
};

const LAYOUT_MODES: [LayoutMode; 3] = [LayoutMode::Right, LayoutMode::Below, LayoutMode::Full];

fn filter_menu_label(mode: &FilterMode) -> &'static str {
    match mode {
        FilterMode::Attachments => "Has attachments",
        other => other.label(),
    }
}

fn layout_menu_label(mode: &LayoutMode) -> &'static str {
    match mode {
        LayoutMode::Right => "Side by side (Right)",
        LayoutMode::Below => "List on top (Below)",
        LayoutMode::Full => "Full window (Full)",
    }
}

fn dispatch_action(
    store: &Entity<MailStore>,
    action: MailAction,
    target: ActionTarget,
    cx: &mut App,
) {
    store.update(cx, |s, cx| {
        s.execute_action(action, target);
        cx.notify();
    });
}

#[allow(clippy::too_many_arguments)]
fn action_btn(
    id: impl Into<ElementId>,
    tone: ButtonTone,
    icon: IconName,
    label: Option<&str>,
    tooltip: &str,
    selected: bool,
    store: &Entity<MailStore>,
    target: ActionTarget,
    action: MailAction,
) -> Button {
    let store = store.clone();
    kit_btn(id, tone, Some(icon), label, Some(tooltip))
        .xsmall()
        .selected(selected)
        .on_click(move |_, _, cx| {
            cx.stop_propagation();
            dispatch_action(&store, action.clone(), target.clone(), cx);
        })
}

fn action_menu_item(
    label: impl Into<SharedString>,
    icon: IconName,
    store: &Entity<MailStore>,
    target: ActionTarget,
    action: MailAction,
) -> PopupMenuItem {
    let store = store.clone();
    PopupMenuItem::new(label)
        .icon(icon)
        .on_click(move |_, _, cx| {
            dispatch_action(&store, action.clone(), target.clone(), cx);
        })
}

#[allow(clippy::too_many_arguments)]
fn store_dropdown_btn<T: Copy + PartialEq + 'static>(
    id: impl Into<ElementId>,
    icon: IconName,
    active_label: &str,
    tooltip: &str,
    selected: bool,
    active: T,
    items: &'static [T],
    label_of: fn(&T) -> &'static str,
    store: Entity<MailStore>,
    apply: fn(&mut MailStore, T),
) -> impl IntoElement {
    kit_btn(
        id,
        ButtonTone::Quiet,
        Some(icon),
        Some(active_label),
        Some(tooltip),
    )
    .xsmall()
    .selected(selected)
    .dropdown_caret(true)
    .dropdown_menu(move |mut menu, _window, _cx| {
        for &value in items {
            let sh = store.clone();
            menu = menu.item(
                PopupMenuItem::new(label_of(&value))
                    .checked(active == value)
                    .on_click(move |_, _, cx| {
                        sh.update(cx, |s, cx| {
                            apply(s, value);
                            cx.notify();
                        });
                    }),
            );
        }
        menu
    })
}

fn folder_menu_icon(kind: &FolderKind) -> IconName {
    match kind {
        FolderKind::Inbox => icons::inbox(),
        FolderKind::Important => icons::sparkles(),
        FolderKind::Archive => icons::archive(),
        FolderKind::Spam => icons::shield_alert(),
        FolderKind::Trash => icons::trash(),
        _ => icons::folder(),
    }
}

/// Events emitted by [`ThreadListView`] to [`WorkspaceView`].
#[derive(Clone, Debug)]
pub enum ThreadListEvent {
    OpenThread(String),
    RequestSync,
    ReplyThread {
        thread_id: String,
        reply_all: bool,
        forward: bool,
    },
}

#[derive(Clone, Debug)]
struct BundleEntry {
    key: String,
    sender_name: String,
    sender_email: String,
    avatar_path: Option<std::path::PathBuf>,
    type_label: String,
    latest_timestamp: String,
    latest_snippet: String,
    latest_ts: i64,
    total_count: usize,
    unread_count: usize,
    thread_indices: Vec<usize>,
    expanded: bool,
}

#[derive(Clone, Debug)]
enum ListEntry {
    Header { label: String, count: usize },
    Bundle(Box<BundleEntry>),
    Thread { idx: usize, indented: bool },
}

struct BuiltListEntries {
    entries: Vec<ListEntry>,
    item_sizes: Rc<Vec<Size<Pixels>>>,
    thread_to_entry: Vec<usize>,
    bundle_count: usize,
}

fn build_list_entries(
    threads: &[Arc<ThreadRow>],
    group_mode: GroupMode,
    expanded_bundles: &HashSet<String>,
    header_h: f32,
    row_h: f32,
) -> BuiltListEntries {
    let mut entries = Vec::with_capacity(threads.len() + 8);
    let mut sizes = Vec::with_capacity(threads.len() + 8);
    let mut thread_to_entry = vec![usize::MAX; threads.len()];

    if !group_mode.is_bundled() {
        let mut i = 0;
        while i < threads.len() {
            let group = if threads[i].date_group.is_empty() {
                "Earlier"
            } else {
                threads[i].date_group.as_str()
            };
            let mut end = i + 1;
            while end < threads.len() {
                let next_group = if threads[end].date_group.is_empty() {
                    "Earlier"
                } else {
                    threads[end].date_group.as_str()
                };
                if next_group != group {
                    break;
                }
                end += 1;
            }
            let count = end - i;
            entries.push(ListEntry::Header {
                label: group.to_owned(),
                count,
            });
            sizes.push(size(px(1.0), px(header_h)));
            for (idx, slot) in thread_to_entry.iter_mut().enumerate().take(end).skip(i) {
                *slot = entries.len();
                entries.push(ListEntry::Thread {
                    idx,
                    indented: false,
                });
                sizes.push(size(px(1.0), px(row_h)));
            }
            i = end;
        }
        return BuiltListEntries {
            entries,
            item_sizes: Rc::new(sizes),
            thread_to_entry,
            bundle_count: 0,
        };
    }

    // Separate Pinned threads at the top, then cluster all remaining threads by semantic email type.
    let mut pinned_indices: Vec<usize> = Vec::new();
    let mut key_to_slot: HashMap<String, usize> = HashMap::new();
    let mut clusters: Vec<Vec<usize>> = Vec::new();

    for (idx, row) in threads.iter().enumerate() {
        if row.date_group == "Pinned" {
            pinned_indices.push(idx);
            continue;
        }
        let key = if row.email_type_key.is_empty() {
            format!("{}::{}", row.sender_email, row.subject)
        } else {
            row.email_type_key.clone()
        };
        if let Some(&slot) = key_to_slot.get(&key) {
            clusters[slot].push(idx);
        } else {
            let slot = clusters.len();
            key_to_slot.insert(key, slot);
            clusters.push(vec![idx]);
        }
    }

    if !pinned_indices.is_empty() {
        entries.push(ListEntry::Header {
            label: "Pinned".to_owned(),
            count: pinned_indices.len(),
        });
        sizes.push(size(px(1.0), px(header_h)));
        for idx in pinned_indices {
            thread_to_entry[idx] = entries.len();
            entries.push(ListEntry::Thread {
                idx,
                indented: false,
            });
            sizes.push(size(px(1.0), px(row_h)));
        }
    }

    enum ClusterItem {
        Bundle(Box<BundleEntry>),
        Single { idx: usize, ts: i64 },
    }

    let mut bundles: Vec<BundleEntry> = Vec::new();
    let mut singles: Vec<(usize, i64)> = Vec::new();
    let mut mixed: Vec<ClusterItem> = Vec::new();

    for mut idxs in clusters {
        idxs.sort_by(|&a, &b| threads[b].timestamp_secs.cmp(&threads[a].timestamp_secs));
        let lead = &threads[idxs[0]];
        if idxs.len() == 1 {
            match group_mode {
                GroupMode::ByTypeCount => singles.push((idxs[0], lead.timestamp_secs)),
                GroupMode::ByTypeNewest | GroupMode::None => mixed.push(ClusterItem::Single {
                    idx: idxs[0],
                    ts: lead.timestamp_secs,
                }),
            }
        } else {
            let key = if lead.email_type_key.is_empty() {
                format!("{}::{}", lead.sender_email, lead.subject)
            } else {
                lead.email_type_key.clone()
            };
            let unread_count = idxs.iter().filter(|&&i| threads[i].unread).count();
            let type_label = if lead.email_type_label.is_empty() {
                lead.subject.clone()
            } else {
                lead.email_type_label.clone()
            };
            let entry = BundleEntry {
                expanded: expanded_bundles.contains(&key),
                key,
                sender_name: if lead.sender_name.is_empty() {
                    lead.sender_email.clone()
                } else {
                    lead.sender_name.clone()
                },
                sender_email: lead.sender_email.clone(),
                avatar_path: lead.avatar_path.clone(),
                type_label,
                latest_timestamp: lead.timestamp.clone(),
                latest_snippet: lead.snippet.clone(),
                latest_ts: lead.timestamp_secs,
                total_count: idxs.len(),
                unread_count,
                thread_indices: idxs,
            };
            match group_mode {
                GroupMode::ByTypeCount => bundles.push(entry),
                GroupMode::ByTypeNewest | GroupMode::None => {
                    mixed.push(ClusterItem::Bundle(Box::new(entry)))
                }
            }
        }
    }

    let bundle_count = match group_mode {
        GroupMode::ByTypeCount => {
            bundles.sort_by(|a, b| {
                b.total_count
                    .cmp(&a.total_count)
                    .then(b.latest_ts.cmp(&a.latest_ts))
            });
            singles.sort_by_key(|a| std::cmp::Reverse(a.1));
            let bc = bundles.len();
            if !bundles.is_empty() {
                let bundled_total: usize = bundles.iter().map(|b| b.total_count).sum();
                entries.push(ListEntry::Header {
                    label: format!("Email types · {bc} groups"),
                    count: bundled_total,
                });
                sizes.push(size(px(1.0), px(header_h)));
                for bundle in bundles {
                    let expanded = bundle.expanded;
                    let child_idxs = bundle.thread_indices.clone();
                    let bundle_entry_idx = entries.len();
                    entries.push(ListEntry::Bundle(Box::new(bundle)));
                    sizes.push(size(px(1.0), px(row_h)));
                    for idx in child_idxs {
                        if expanded {
                            thread_to_entry[idx] = entries.len();
                            entries.push(ListEntry::Thread {
                                idx,
                                indented: true,
                            });
                            sizes.push(size(px(1.0), px(row_h)));
                        } else {
                            thread_to_entry[idx] = bundle_entry_idx;
                        }
                    }
                }
            }
            if !singles.is_empty() {
                entries.push(ListEntry::Header {
                    label: "Individual".to_owned(),
                    count: singles.len(),
                });
                sizes.push(size(px(1.0), px(header_h)));
                for (idx, _) in singles {
                    thread_to_entry[idx] = entries.len();
                    entries.push(ListEntry::Thread {
                        idx,
                        indented: false,
                    });
                    sizes.push(size(px(1.0), px(row_h)));
                }
            }
            bc
        }
        GroupMode::ByTypeNewest | GroupMode::None => {
            mixed.sort_by(|a, b| {
                let ts_a = match a {
                    ClusterItem::Bundle(x) => x.latest_ts,
                    ClusterItem::Single { ts, .. } => *ts,
                };
                let ts_b = match b {
                    ClusterItem::Bundle(x) => x.latest_ts,
                    ClusterItem::Single { ts, .. } => *ts,
                };
                ts_b.cmp(&ts_a)
            });
            let bc = mixed
                .iter()
                .filter(|m| matches!(m, ClusterItem::Bundle(_)))
                .count();
            let total_non_pinned = threads.len().saturating_sub(
                entries
                    .iter()
                    .filter(|e| matches!(e, ListEntry::Thread { .. }))
                    .count(),
            );
            if total_non_pinned > 0 {
                let label = if bc > 0 {
                    format!("Grouped by type · {bc} bundles")
                } else {
                    "Grouped by type".to_owned()
                };
                entries.push(ListEntry::Header {
                    label,
                    count: total_non_pinned,
                });
                sizes.push(size(px(1.0), px(header_h)));
            }
            for item in mixed {
                match item {
                    ClusterItem::Bundle(bundle) => {
                        let expanded = bundle.expanded;
                        let child_idxs = bundle.thread_indices.clone();
                        let bundle_entry_idx = entries.len();
                        entries.push(ListEntry::Bundle(bundle));
                        sizes.push(size(px(1.0), px(row_h)));
                        for idx in child_idxs {
                            if expanded {
                                thread_to_entry[idx] = entries.len();
                                entries.push(ListEntry::Thread {
                                    idx,
                                    indented: true,
                                });
                                sizes.push(size(px(1.0), px(row_h)));
                            } else {
                                thread_to_entry[idx] = bundle_entry_idx;
                            }
                        }
                    }
                    ClusterItem::Single { idx, .. } => {
                        thread_to_entry[idx] = entries.len();
                        entries.push(ListEntry::Thread {
                            idx,
                            indented: false,
                        });
                        sizes.push(size(px(1.0), px(row_h)));
                    }
                }
            }
            bc
        }
    };

    BuiltListEntries {
        entries,
        item_sizes: Rc::new(sizes),
        thread_to_entry,
        bundle_count,
    }
}

pub struct ThreadListView {
    store: Entity<MailStore>,
    search_input: Entity<InputState>,
    range_from_input: Entity<InputState>,
    range_to_input: Entity<InputState>,
    show_custom_range: bool,
    custom_range_error: Option<String>,
    expanded_bundles: HashSet<String>,
    bundle_expand_version: u64,
    cached_bundle_expand_version: u64,
    cached_group_mode: GroupMode,
    bundle_count: usize,
    scroll_handle: VirtualListScrollHandle,
    cached_version: u64,
    cached_row_height_bits: u32,
    cached_header_height_bits: u32,
    entries: Vec<ListEntry>,
    item_sizes: Rc<Vec<Size<Pixels>>>,
    thread_to_entry: Vec<usize>,
    _subscriptions: Vec<Subscription>,
}

impl EventEmitter<ThreadListEvent> for ThreadListView {}

impl ThreadListView {
    pub fn new(store: Entity<MailStore>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let initial_q = store.read(cx).search_query().to_owned();
        let search_input = cx.new(|cx| {
            InputState::new(window, cx)
                .placeholder("Search mail… (/)")
                .clean_on_escape()
                .default_value(initial_q)
        });
        let range_from_input = cx.new(|cx| {
            InputState::new(window, cx)
                .placeholder("From (e.g. 2026-12-20 or 7d)")
                .clean_on_escape()
        });
        let range_to_input = cx.new(|cx| {
            InputState::new(window, cx)
                .placeholder("To (e.g. today or 2026-12-27)")
                .clean_on_escape()
        });

        let sub_input = cx.subscribe_in(&search_input, window, {
            let store = store.clone();
            move |_, input, ev: &InputEvent, _, cx| {
                if matches!(ev, InputEvent::Change) {
                    let q = input.read(cx).value().to_string();
                    store.update(cx, |s, cx| {
                        s.set_search_query(q);
                        cx.notify();
                    });
                }
            }
        });

        let on_range_event = |this: &mut Self,
                              _: &Entity<InputState>,
                              ev: &InputEvent,
                              _: &mut Window,
                              cx: &mut Context<Self>| match ev {
            InputEvent::PressEnter { .. } => this.apply_custom_range(cx),
            InputEvent::Change if this.custom_range_error.take().is_some() => cx.notify(),
            _ => {}
        };
        let sub_from = cx.subscribe_in(&range_from_input, window, on_range_event);
        let sub_to = cx.subscribe_in(&range_to_input, window, on_range_event);

        let revision = |s: &MailStore| {
            (
                s.list_version(),
                s.prefs_version(),
                s.selection_version(),
                s.status_version(),
                s.is_syncing(),
            )
        };
        let mut previous = revision(store.read(cx));
        let sub_store = cx.observe(&store, move |_, store, cx| {
            let next = revision(store.read(cx));
            if previous != next {
                previous = next;
                cx.notify();
            }
        });

        Self {
            store,
            search_input,
            range_from_input,
            range_to_input,
            show_custom_range: false,
            custom_range_error: None,
            expanded_bundles: HashSet::new(),
            bundle_expand_version: 0,
            cached_bundle_expand_version: u64::MAX,
            cached_group_mode: GroupMode::None,
            bundle_count: 0,
            scroll_handle: VirtualListScrollHandle::new(),
            cached_version: u64::MAX,
            cached_row_height_bits: 0,
            cached_header_height_bits: 0,
            entries: Vec::new(),
            item_sizes: Rc::new(Vec::new()),
            thread_to_entry: Vec::new(),
            _subscriptions: vec![sub_input, sub_from, sub_to, sub_store],
        }
    }

    fn toggle_bundle(&mut self, key: String, cx: &mut Context<Self>) {
        if !self.expanded_bundles.remove(&key) {
            self.expanded_bundles.insert(key);
        }
        self.bundle_expand_version = self.bundle_expand_version.wrapping_add(1);
        cx.notify();
    }

    fn apply_custom_range(&mut self, cx: &mut Context<Self>) {
        let from_raw = self.range_from_input.read(cx).value().trim().to_owned();
        let to_raw = self.range_to_input.read(cx).value().trim().to_owned();
        let now = unix_now();
        if from_raw.is_empty() && to_raw.is_empty() {
            self.custom_range_error = None;
            self.show_custom_range = false;
            self.store.update(cx, |s, cx| {
                s.set_time_range(TimeRange::AllTime);
                cx.notify();
            });
            cx.notify();
            return;
        }
        let start_ts = if from_raw.is_empty() {
            i64::MIN
        } else {
            let Some(ts) = parse_date_range_bound(&from_raw, now, false) else {
                self.custom_range_error = Some(
                    "Invalid From date. Try YYYY-MM-DD, '7d', 'Dec 20', or 'yesterday'.".into(),
                );
                cx.notify();
                return;
            };
            ts
        };
        let end_ts = if to_raw.is_empty() {
            i64::MAX
        } else {
            let Some(ts) = parse_date_range_bound(&to_raw, now, true) else {
                self.custom_range_error =
                    Some("Invalid To date. Try YYYY-MM-DD, 'today', or 'Dec 27'.".into());
                cx.notify();
                return;
            };
            ts
        };
        if start_ts > end_ts {
            self.custom_range_error = Some("From date must be on or before To date.".into());
            cx.notify();
            return;
        }
        let label = match (from_raw.is_empty(), to_raw.is_empty()) {
            (false, false) => format!("{from_raw} → {to_raw}"),
            (false, true) => format!("From {from_raw}"),
            (true, false) => format!("Until {to_raw}"),
            (true, true) => "All time".into(),
        };
        self.custom_range_error = None;
        self.store.update(cx, |s, cx| {
            s.set_time_range(TimeRange::Custom {
                start_ts,
                end_ts,
                label,
            });
            cx.notify();
        });
        cx.notify();
    }

    pub fn focus_search(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.search_input
            .update(cx, |input, cx| input.focus(window, cx));
    }

    /// Navigate threads in visual list order (matching bundle order when grouped).
    /// Returns `true` if navigation was handled against the rendered entries.
    pub fn move_visual_selection(&mut self, delta: isize, cx: &mut Context<Self>) -> bool {
        if !self.cached_group_mode.is_bundled() || self.entries.is_empty() {
            return false;
        }
        let ordered: Vec<(usize, usize)> = self
            .entries
            .iter()
            .enumerate()
            .filter_map(|(entry_idx, entry)| match entry {
                ListEntry::Thread { idx, .. } => Some((entry_idx, *idx)),
                ListEntry::Bundle(b) if !b.expanded => {
                    b.thread_indices.first().map(|&idx| (entry_idx, idx))
                }
                _ => None,
            })
            .collect();
        if ordered.is_empty() {
            return false;
        }
        let target_entry = {
            let store = self.store.read(cx);
            let threads = store.visible_threads();
            let current_pos = store
                .selected_thread_id()
                .and_then(|sel| {
                    ordered.iter().position(|&(entry_idx, tidx)| {
                        if threads.get(tidx).is_some_and(|t| t.id == sel) {
                            return true;
                        }
                        if let Some(ListEntry::Bundle(b)) = self.entries.get(entry_idx) {
                            return b
                                .thread_indices
                                .iter()
                                .any(|&i| threads.get(i).is_some_and(|t| t.id == sel));
                        }
                        false
                    })
                })
                .unwrap_or(0);
            let next_pos =
                (current_pos as isize + delta).clamp(0, (ordered.len() - 1) as isize) as usize;
            let (entry_idx, tidx) = ordered[next_pos];
            let next_id = threads.get(tidx).map(|t| t.id.clone());
            (entry_idx, next_id)
        };
        if let (entry_idx, Some(tid)) = target_entry {
            self.store.update(cx, |s, cx| {
                s.select_thread(Some(tid));
                cx.notify();
            });
            self.scroll_handle
                .scroll_to_item(entry_idx, ScrollStrategy::Nearest);
            return true;
        }
        false
    }

    pub fn scroll_selected_into_view(&self, cx: &Context<Self>) {
        let store = self.store.read(cx);
        let Some(sel_id) = store.selected_thread_id() else {
            return;
        };
        let threads = store.visible_threads();
        let Some(thread_idx) = threads.iter().position(|t| t.id == sel_id) else {
            return;
        };
        if let Some(&entry_idx) = self.thread_to_entry.get(thread_idx)
            && entry_idx != usize::MAX
        {
            self.scroll_handle
                .scroll_to_item(entry_idx, ScrollStrategy::Nearest);
        }
    }

    fn render_entries(
        &mut self,
        range: Range<usize>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Vec<AnyElement> {
        let store = self.store.read(cx);
        let tokens = S2Tokens::from_prefs(window, store.prefs());
        let selected_id = store.selected_thread_id();
        let is_screener = store.active_split() == SplitKind::Screener;
        let any_checked = store.checked_count() > 0;
        let move_targets: Rc<[FolderKind]> = Rc::from(store.available_move_targets());
        let threads = store.visible_threads();

        let store_handle = self.store.clone();
        let list_entity = cx.entity();

        range
            .filter_map(|entry_idx| {
                let entry = self.entries.get(entry_idx)?;
                match entry {
                    ListEntry::Header { label, count } => {
                        Some(date_group_header(&tokens, label, *count).into_any_element())
                    }
                    ListEntry::Bundle(bundle) => {
                        let thread_ids: Vec<String> = bundle
                            .thread_indices
                            .iter()
                            .filter_map(|&idx| threads.get(idx).map(|t| t.id.clone()))
                            .collect();
                        let contains_selected = !bundle.expanded
                            && selected_id.is_some_and(|sel| thread_ids.iter().any(|id| id == sel));
                        Some(
                            render_bundle_row(
                                entry_idx,
                                bundle,
                                contains_selected,
                                thread_ids,
                                Rc::clone(&move_targets),
                                &tokens,
                                store_handle.clone(),
                                list_entity.clone(),
                            )
                            .into_any_element(),
                        )
                    }
                    ListEntry::Thread {
                        idx: thread_idx,
                        indented,
                    } => {
                        let row = threads.get(*thread_idx)?;
                        let selected = selected_id == Some(row.id.as_str());
                        let checked = store.is_checked(&row.id);
                        let pinned = store.is_pinned(&row.id);
                        let is_vip = store.is_vip(&row.sender_email);
                        Some(
                            render_thread_row(
                                *thread_idx,
                                row.as_ref(),
                                *indented,
                                selected,
                                checked,
                                pinned,
                                is_vip,
                                any_checked,
                                is_screener,
                                Rc::clone(&move_targets),
                                &tokens,
                                store_handle.clone(),
                                list_entity.clone(),
                            )
                            .into_any_element(),
                        )
                    }
                }
            })
            .collect()
    }
}

#[allow(clippy::too_many_arguments)]
fn render_bundle_row(
    entry_idx: usize,
    bundle: &BundleEntry,
    contains_selected: bool,
    thread_ids: Vec<String>,
    move_targets: Rc<[FolderKind]>,
    tokens: &S2Tokens,
    store: Entity<MailStore>,
    list_entity: Entity<ThreadListView>,
) -> impl IntoElement {
    let hover_bg = tokens.hover_bg;
    let group_name: SharedString = format!("bundle-row-{entry_idx}").into();
    let toggle_key = bundle.key.clone();
    let list_toggle = list_entity.clone();
    let target = ActionTarget::Threads(thread_ids.clone());
    let bundle_label_sel = format!("{} · {}", bundle.sender_name, bundle.type_label);

    let quick_actions = {
        let store_sel = store.clone();
        let ids_sel = thread_ids.clone();
        let label_sel = bundle_label_sel.clone();
        div()
            .invisible()
            .group_hover(group_name.clone(), |s| s.visible())
            .absolute()
            .right(px(tokens.pad_x()))
            .top_0()
            .bottom_0()
            .flex()
            .items_center()
            .child(
                row_bond(tokens)
                    .px(px(tokens.gap_bond()))
                    .py(px(2.0))
                    .rounded(px(RADIUS_MD))
                    .bg(tokens.surface(SurfaceLayer::Elevated))
                    .border_1()
                    .border_color(tokens.border)
                    .shadow(tokens.shadow_elevated())
                    .child(action_btn(
                        ("bundle-done", entry_idx),
                        ButtonTone::Quiet,
                        icons::check(),
                        None,
                        "Done — archive all in group",
                        false,
                        &store,
                        target.clone(),
                        MailAction::Archive,
                    ))
                    .child(action_btn(
                        ("bundle-read", entry_idx),
                        ButtonTone::Quiet,
                        icons::mail(),
                        None,
                        "Mark all read in group",
                        false,
                        &store,
                        target.clone(),
                        MailAction::SetRead(true),
                    ))
                    .child(
                        kit_btn(
                            ("bundle-select", entry_idx),
                            ButtonTone::Quiet,
                            Some(icons::shield_check()),
                            None,
                            Some("Select all emails in this group"),
                        )
                        .xsmall()
                        .on_click(move |_, _, cx| {
                            cx.stop_propagation();
                            store_sel.update(cx, |s, cx| {
                                s.select_threads_checked(&ids_sel, &label_sel);
                                cx.notify();
                            });
                        }),
                    )
                    .child(action_btn(
                        ("bundle-trash", entry_idx),
                        ButtonTone::Quiet,
                        icons::trash(),
                        None,
                        "Move all in group to Trash",
                        false,
                        &store,
                        target.clone(),
                        MailAction::Trash,
                    )),
            )
    };

    let row_bg = if contains_selected {
        tokens.selected_bg
    } else if bundle.expanded {
        tokens.surface(SurfaceLayer::Layer1)
    } else {
        tokens.surface(SurfaceLayer::Layer2)
    };

    let store_ctx = store.clone();
    let ids_ctx = thread_ids;
    let label_ctx = bundle_label_sel;
    let move_targets_ctx = move_targets;

    div()
        .id(("bundle-row", entry_idx))
        .group(group_name)
        .relative()
        .w_full()
        .h(px(tokens.row_height()))
        .pl(px(tokens.gap_bond()))
        .pr(px(tokens.pad_x()))
        .py(px(tokens.pad_y()))
        .bg(row_bg)
        .border_b_1()
        .border_color(tokens.border)
        .flex()
        .flex_row()
        .items_center()
        .gap(px(tokens.gap_peer()))
        .cursor_pointer()
        .hover(move |s| s.bg(hover_bg))
        .on_click(move |_, _, cx| {
            let key = toggle_key.clone();
            list_toggle.update(cx, |view, cx| view.toggle_bundle(key, cx));
        })
        .child(
            row_bond(tokens)
                .flex_shrink_0()
                .child(icons::icon(
                    if bundle.expanded {
                        icons::chevron_down()
                    } else {
                        icons::chevron_right()
                    },
                    13.0,
                    tokens.text_muted,
                ))
                .child(sender_avatar(
                    tokens,
                    &bundle.sender_email,
                    &bundle.sender_name,
                    bundle.avatar_path.as_deref(),
                    28.0,
                )),
        )
        .child(
            div()
                .flex_1()
                .min_w_0()
                .flex()
                .flex_col()
                .gap(px(2.0))
                .child(
                    div()
                        .w_full()
                        .flex()
                        .flex_row()
                        .items_center()
                        .justify_between()
                        .gap(px(tokens.gap_peer()))
                        .child(
                            row_bond(tokens)
                                .min_w_0()
                                .flex_1()
                                .overflow_hidden()
                                .child(
                                    div()
                                        .min_w_0()
                                        .truncate()
                                        .text_size(px(tokens.text(TYPE_TITLE_S)))
                                        .font_weight(WEIGHT_BOLD)
                                        .text_color(tokens.text_primary)
                                        .child(bundle.sender_name.clone()),
                                )
                                .child(pill_tag(
                                    tokens,
                                    if bundle.unread_count > 0 {
                                        tokens.accent_soft
                                    } else {
                                        tokens.gray_100
                                    },
                                    if bundle.unread_count > 0 {
                                        tokens.accent
                                    } else {
                                        tokens.text_secondary
                                    },
                                    bundle.total_count.to_string(),
                                ))
                                .when(bundle.unread_count > 0, |el| {
                                    let unread_lbl = if bundle.unread_count == bundle.total_count {
                                        "all unread".to_owned()
                                    } else {
                                        format!("{} new", bundle.unread_count)
                                    };
                                    el.child(pill_tag(
                                        tokens,
                                        tokens.gray_100,
                                        tokens.text_secondary,
                                        unread_lbl,
                                    ))
                                }),
                        )
                        .child(
                            div()
                                .flex_shrink_0()
                                .text_size(px(tokens.text(TYPE_DETAIL)))
                                .font_weight(if bundle.unread_count > 0 {
                                    WEIGHT_BOLD
                                } else {
                                    WEIGHT_REGULAR
                                })
                                .text_color(if bundle.unread_count > 0 {
                                    tokens.accent
                                } else {
                                    tokens.text_muted
                                })
                                .child(bundle.latest_timestamp.clone()),
                        ),
                )
                .child(
                    div()
                        .w_full()
                        .min_w_0()
                        .truncate()
                        .text_size(px(tokens.text(TYPE_BODY_S)))
                        .font_weight(if bundle.unread_count > 0 {
                            WEIGHT_MEDIUM
                        } else {
                            WEIGHT_REGULAR
                        })
                        .text_color(tokens.text_secondary)
                        .child(if bundle.latest_snippet.is_empty() {
                            bundle.type_label.clone()
                        } else {
                            format!("{} — {}", bundle.type_label, bundle.latest_snippet)
                        }),
                ),
        )
        .child(quick_actions)
        .context_menu(move |mut menu, _window, _cx| {
            let store_s = store_ctx.clone();
            let ids_s = ids_ctx.clone();
            let lbl_s = label_ctx.clone();
            let batch_target = ActionTarget::Threads(ids_ctx.clone());
            menu = menu
                .item(
                    PopupMenuItem::new(format!("Select all ({})", ids_s.len()))
                        .icon(icons::shield_check())
                        .on_click(move |_, _, cx| {
                            store_s.update(cx, |s, cx| {
                                s.select_threads_checked(&ids_s, &lbl_s);
                                cx.notify();
                            });
                        }),
                )
                .item(action_menu_item(
                    format!("Archive all ({})", ids_ctx.len()),
                    icons::archive(),
                    &store_ctx,
                    batch_target.clone(),
                    MailAction::Archive,
                ))
                .item(action_menu_item(
                    "Mark all read",
                    icons::mail(),
                    &store_ctx,
                    batch_target.clone(),
                    MailAction::SetRead(true),
                ))
                .separator();
            for dest in move_targets_ctx.iter() {
                if matches!(dest, FolderKind::Archive | FolderKind::Trash) {
                    continue;
                }
                let dest_label = dest.label();
                menu = menu.item(action_menu_item(
                    format!("Move all to {dest_label}"),
                    folder_menu_icon(dest),
                    &store_ctx,
                    batch_target.clone(),
                    MailAction::MoveTo(dest_label),
                ));
            }
            menu.separator().item(action_menu_item(
                format!("Move all ({}) to Trash", ids_ctx.len()),
                icons::trash(),
                &store_ctx,
                batch_target,
                MailAction::Trash,
            ))
        })
}

#[allow(clippy::too_many_arguments)]
fn render_thread_row(
    idx: usize,
    row: &ThreadRow,
    indented: bool,
    selected: bool,
    checked: bool,
    pinned: bool,
    is_vip: bool,
    any_checked: bool,
    is_screener: bool,
    move_targets: Rc<[FolderKind]>,
    tokens: &S2Tokens,
    store: Entity<MailStore>,
    list_entity: Entity<ThreadListView>,
) -> impl IntoElement {
    let tid = row.id.clone();
    let tid_click = tid.clone();
    let hover_bg = tokens.hover_bg;
    let group_name: gpui_kit::SharedString = format!("thread-row-{idx}").into();

    let sender_display = if row.sender_name.is_empty() {
        row.sender_email.clone()
    } else {
        row.sender_name.clone()
    };

    let dmarc_bad = matches!(row.dmarc, DmarcStatus::Fail | DmarcStatus::Suspicious);

    // Compact hover quick-actions routed through MailAction without changing active selection
    let quick_actions = {
        let specs: [(&str, IconName, &str, bool, MailAction); 5] = [
            (
                "row-done",
                icons::check(),
                "Done — mark read & archive (E)",
                false,
                MailAction::Archive,
            ),
            (
                "row-snooze",
                icons::clock(),
                "Snooze until tomorrow",
                false,
                MailAction::Snooze(SnoozePreset::TomorrowMorning),
            ),
            (
                "row-star",
                if row.starred {
                    icons::star_filled()
                } else {
                    icons::star()
                },
                if row.starred {
                    "Unstar (S)"
                } else {
                    "Star (S)"
                },
                row.starred,
                MailAction::ToggleStar,
            ),
            (
                "row-read",
                if row.unread {
                    icons::eye()
                } else {
                    icons::eye_off()
                },
                if row.unread {
                    "Mark as read (U)"
                } else {
                    "Mark as unread (U)"
                },
                false,
                MailAction::ToggleRead,
            ),
            (
                "row-trash",
                icons::trash(),
                "Move to Trash (#)",
                false,
                MailAction::Trash,
            ),
        ];

        div()
            .absolute()
            .right(px(tokens.pad_x()))
            .bottom(px(tokens.pad_y()))
            .px(px(tokens.gap_bond()))
            .py(px(2.0))
            .rounded(px(RADIUS_MD))
            .bg(tokens.surface(SurfaceLayer::Elevated))
            .border_1()
            .border_color(tokens.border)
            .flex()
            .flex_row()
            .items_center()
            .gap(px(2.0))
            .opacity(0.0)
            .group_hover(group_name.clone(), |s| s.opacity(1.0))
            .children(specs.into_iter().map(|(id, icon, tip, selected, action)| {
                action_btn(
                    (id, idx),
                    ButtonTone::Quiet,
                    icon,
                    None,
                    tip,
                    selected,
                    &store,
                    ActionTarget::Thread(tid.clone()),
                    action,
                )
            }))
    };

    let screener_pills = is_screener.then(|| {
        row_bond(tokens)
            .flex_shrink_0()
            .child(action_btn(
                ("screener-allow", idx),
                ButtonTone::Secondary,
                icons::check(),
                Some("Allow"),
                "Allow sender into Inbox (Y)",
                false,
                &store,
                ActionTarget::Thread(tid.clone()),
                MailAction::ApproveSender,
            ))
            .child(action_btn(
                ("screener-block", idx),
                ButtonTone::Negative,
                icons::close(),
                Some("Block"),
                "Block sender (N)",
                false,
                &store,
                ActionTarget::Thread(tid.clone()),
                MailAction::BlockSender,
            ))
    });

    let row_bg = if checked {
        tokens.accent_soft
    } else if selected {
        tokens.selected_bg
    } else {
        tokens.surface(SurfaceLayer::Layer2)
    };

    let store_click = store.clone();
    let store_check = store.clone();
    let tid_check = tid.clone();
    let list_click = list_entity.clone();
    let store_ctx = store;
    let list_ctx = list_entity;
    let tid_ctx = tid;
    let sender_email_ctx = row.sender_email.clone();
    let move_targets_ctx = move_targets;
    let starred_ctx = row.starred;
    let unread_ctx = row.unread;
    let pinned_ctx = pinned;
    let vip_ctx = is_vip;

    let snippet_tail = if row.snippet.trim().is_empty() {
        String::new()
    } else {
        format!(" — {}", row.snippet.trim())
    };

    // Avatar/Logo <-> Checkbox morph: checkbox stays completely hidden until the user
    // hovers directly over the sender avatar/logo (or the row is checked / bulk-select active).
    let avatar_sz = tokens.avatar_row_size();
    let avatar_group: SharedString = format!("row-avatar-{idx}").into();
    let show_checkbox_always = checked || any_checked;
    let avatar_checkbox_slot = div()
        .id(("row-check", idx))
        .group(avatar_group.clone())
        .relative()
        .w(px(avatar_sz))
        .h(px(avatar_sz))
        .flex_shrink_0()
        .cursor_pointer()
        .on_click(move |ev, _, cx| {
            cx.stop_propagation();
            let shift = ev.modifiers().shift;
            store_check.update(cx, |s, cx| {
                if shift {
                    s.check_range_to(&tid_check);
                } else {
                    s.toggle_check_thread(&tid_check);
                }
                cx.notify();
            });
        })
        // Underlying sender logo / avatar (fades out when checkbox takes over)
        .child(
            div()
                .w_full()
                .h_full()
                .when(show_checkbox_always, |el| el.opacity(0.0))
                .when(!show_checkbox_always, |el| {
                    el.group_hover(avatar_group.clone(), |s| s.opacity(0.0))
                })
                .child(sender_avatar(
                    tokens,
                    &row.sender_name,
                    &row.sender_email,
                    row.avatar_path.as_deref(),
                    avatar_sz,
                )),
        )
        // Checkbox overlay: 0% opacity by default, reveals cleanly on avatar hover or when active
        .child(
            div()
                .absolute()
                .inset_0()
                .rounded(px(RADIUS_PILL))
                .bg(if checked {
                    tokens.accent
                } else {
                    tokens.surface(SurfaceLayer::Layer2)
                })
                .border_1()
                .border_color(if checked {
                    tokens.accent
                } else {
                    tokens.border_strong
                })
                .flex()
                .items_center()
                .justify_center()
                .when(!show_checkbox_always, |el| {
                    el.opacity(0.0)
                        .group_hover(avatar_group.clone(), |s| s.opacity(1.0))
                })
                .when(checked, |el| {
                    el.child(icons::icon(icons::check(), 13.0, tokens.on_accent))
                }),
        );

    div()
        .id(("thread-row", idx))
        .group(group_name)
        .relative()
        .w_full()
        .h(px(tokens.row_height()))
        .pl(px(if indented {
            tokens.gap_bond() + 18.0
        } else {
            tokens.gap_bond()
        }))
        .pr(px(tokens.pad_x()))
        .py(px(tokens.pad_y()))
        .bg(row_bg)
        .border_b_1()
        .when(indented, |el| {
            el.border_l_2().border_color(tokens.accent_soft)
        })
        .border_color(tokens.border)
        .flex()
        .flex_row()
        .items_center()
        .gap(px(tokens.gap_peer()))
        .cursor_pointer()
        .when(!selected && !checked, |el| {
            el.hover(move |s| s.bg(hover_bg))
        })
        .on_click(move |ev, _, cx| {
            if ev.modifiers().shift {
                store_click.update(cx, |s, cx| {
                    s.check_range_to(&tid_click);
                    cx.notify();
                });
                return;
            }
            if ev.modifiers().control {
                store_click.update(cx, |s, cx| {
                    s.toggle_check_thread(&tid_click);
                    cx.notify();
                });
                return;
            }
            store_click.update(cx, |s, cx| {
                s.select_thread(Some(tid_click.clone()));
                cx.notify();
            });
            list_click.update(cx, |_, cx| {
                cx.emit(ThreadListEvent::OpenThread(tid_click.clone()));
            });
        })
        // Fixed outer unread indicator gutter + avatar/checkbox morph keeps
        // avatar, sender, subject, and timestamp X-coordinates 100% invariant.
        .child(
            row_bond(tokens)
                .flex_shrink_0()
                .child(
                    div()
                        .w(px(6.0))
                        .h(px(6.0))
                        .flex_shrink_0()
                        .when(row.unread, |el| el.child(status_dot(tokens))),
                )
                .child(avatar_checkbox_slot),
        )
        // Tightly bonded 2-line content column (sender+meta tightly coupled to subject+snippet)
        .child(
            div()
                .flex_1()
                .min_w_0()
                .flex()
                .flex_col()
                .gap(px(2.0))
                // Line 1: Sender + semantic pills + timestamp
                .child(
                    div()
                        .w_full()
                        .flex()
                        .flex_row()
                        .items_center()
                        .justify_between()
                        .gap(px(tokens.gap_peer()))
                        .child(
                            row_bond(tokens)
                                .flex_1()
                                .min_w_0()
                                .overflow_hidden()
                                .child(
                                    div()
                                        .min_w_0()
                                        .truncate()
                                        .text_size(px(tokens.text(TYPE_TITLE_S)))
                                        .font_weight(if row.unread {
                                            WEIGHT_BOLD
                                        } else {
                                            WEIGHT_MEDIUM
                                        })
                                        .text_color(if selected {
                                            tokens.selected_fg
                                        } else {
                                            tokens.text_primary
                                        })
                                        .child(sender_display),
                                )
                                .when(dmarc_bad, |el| {
                                    let (bg, fg, lbl) = if row.dmarc == DmarcStatus::Suspicious {
                                        (tokens.negative_soft, tokens.negative, "Suspicious")
                                    } else {
                                        (tokens.notice_soft, tokens.notice, "Unverified")
                                    };
                                    el.child(pill_tag(tokens, bg, fg, lbl))
                                })
                                .when(pinned, |el| {
                                    el.child(pill_tag(
                                        tokens,
                                        tokens.accent_soft,
                                        tokens.accent,
                                        "Pinned",
                                    ))
                                })
                                .when(is_vip, |el| {
                                    el.child(pill_tag(
                                        tokens,
                                        tokens.notice_soft,
                                        tokens.notice,
                                        "VIP",
                                    ))
                                })
                                .when(row.starred, |el| {
                                    el.child(icons::icon(icons::star_filled(), 12.0, tokens.notice))
                                })
                                .when(row.has_attachments, |el| {
                                    el.child(icons::icon(
                                        icons::attachment(),
                                        12.0,
                                        tokens.text_muted,
                                    ))
                                })
                                .when(row.message_count > 1, |el| {
                                    el.child(pill_tag(
                                        tokens,
                                        tokens.gray_100,
                                        tokens.text_muted,
                                        row.message_count.to_string(),
                                    ))
                                })
                                .when(row.needs_reply, |el| {
                                    el.child(pill_tag(
                                        tokens,
                                        tokens.notice_soft,
                                        tokens.notice,
                                        "Follow up",
                                    ))
                                }),
                        )
                        .child(
                            div()
                                .flex_shrink_0()
                                .text_size(px(tokens.text(TYPE_DETAIL)))
                                .text_color(tokens.text_muted)
                                .child(row.timestamp.clone()),
                        ),
                )
                // Line 2: Intrinsic subject + snippet budget (snippet drops before squeezing subjects)
                .child(
                    div()
                        .w_full()
                        .flex()
                        .flex_row()
                        .items_center()
                        .justify_between()
                        .gap(px(tokens.gap_peer()))
                        .child(
                            div()
                                .flex_1()
                                .min_w_0()
                                .flex()
                                .flex_row()
                                .items_baseline()
                                .overflow_hidden()
                                .child(
                                    div()
                                        .min_w_0()
                                        .truncate()
                                        .text_size(px(tokens.text(TYPE_BODY_S)))
                                        .font_weight(if row.unread {
                                            WEIGHT_MEDIUM
                                        } else {
                                            WEIGHT_REGULAR
                                        })
                                        .text_color(tokens.text_primary)
                                        .child(row.subject.clone()),
                                )
                                .when(!snippet_tail.is_empty(), |el| {
                                    el.child(
                                        div()
                                            .flex_1()
                                            .min_w_0()
                                            .truncate()
                                            .text_size(px(tokens.text(TYPE_DETAIL)))
                                            .text_color(tokens.text_muted)
                                            .child(snippet_tail),
                                    )
                                }),
                        )
                        .when_some(screener_pills, |el, pills| el.child(pills)),
                ),
        )
        .when(!is_screener, |el| el.child(quick_actions))
        .context_menu(move |mut menu, _window, _cx| {
            let target = ActionTarget::Thread(tid_ctx.clone());

            let sender_ops: [(&str, IconName, fn(&mut MailStore, &str)); 4] = [
                ("Select all from this sender", icons::check(), |s, e| {
                    s.select_by_sender(e);
                }),
                (
                    "Sweep: Archive all from sender",
                    icons::archive(),
                    |s, e| {
                        s.sweep_sender(e, false, false);
                    },
                ),
                (
                    "Sweep: Keep latest & archive older",
                    icons::archive(),
                    |s, e| {
                        s.sweep_sender(e, true, false);
                    },
                ),
                ("Sweep: Trash all from sender", icons::trash(), |s, e| {
                    s.sweep_sender(e, false, true);
                }),
            ];
            for (label, icon, apply) in sender_ops {
                let sh = store_ctx.clone();
                let email = sender_email_ctx.clone();
                menu = menu.item(
                    PopupMenuItem::new(label)
                        .icon(icon)
                        .on_click(move |_, _, cx| {
                            sh.update(cx, |s, cx| {
                                apply(s, &email);
                                cx.notify();
                            });
                        }),
                );
            }
            menu = menu.separator();

            for (label, icon, reply_all, forward) in [
                ("Reply", icons::reply(), false, false),
                ("Reply All", icons::reply(), true, false),
                ("Forward", icons::forward(), false, true),
            ] {
                let le = list_ctx.clone();
                let tid = tid_ctx.clone();
                menu = menu.item(
                    PopupMenuItem::new(label)
                        .icon(icon)
                        .on_click(move |_, _, cx| {
                            le.update(cx, |_, cx| {
                                cx.emit(ThreadListEvent::ReplyThread {
                                    thread_id: tid.clone(),
                                    reply_all,
                                    forward,
                                });
                            });
                        }),
                );
            }
            menu = menu.separator();

            let thread_actions: [(&str, IconName, MailAction); 7] = [
                (
                    "Done — mark read & archive (E)",
                    icons::check(),
                    MailAction::Archive,
                ),
                (
                    if starred_ctx {
                        "Unstar (S)"
                    } else {
                        "Star (S)"
                    },
                    if starred_ctx {
                        icons::star_off()
                    } else {
                        icons::star()
                    },
                    MailAction::ToggleStar,
                ),
                (
                    if pinned_ctx {
                        "Unpin Thread (P)"
                    } else {
                        "Pin to Top (P)"
                    },
                    icons::sparkles(),
                    MailAction::TogglePin,
                ),
                (
                    if vip_ctx {
                        "Remove VIP Sender"
                    } else {
                        "Mark Sender as VIP"
                    },
                    icons::star(),
                    MailAction::ToggleVip,
                ),
                (
                    if unread_ctx {
                        "Mark as Read (U)"
                    } else {
                        "Mark as Unread (U)"
                    },
                    if unread_ctx {
                        icons::eye()
                    } else {
                        icons::eye_off()
                    },
                    MailAction::ToggleRead,
                ),
                (
                    "Snooze Tomorrow",
                    icons::clock(),
                    MailAction::Snooze(SnoozePreset::TomorrowMorning),
                ),
                ("Unsubscribe", icons::bell(), MailAction::Unsubscribe),
            ];
            for (label, icon, action) in thread_actions {
                menu = menu.item(action_menu_item(
                    label,
                    icon,
                    &store_ctx,
                    target.clone(),
                    action,
                ));
            }
            menu = menu.separator();

            for dest in move_targets_ctx.iter() {
                if matches!(dest, FolderKind::Archive | FolderKind::Trash) {
                    continue;
                }
                let dest_label = dest.label();
                menu = menu.item(action_menu_item(
                    format!("Move to {dest_label}"),
                    icons::folder(),
                    &store_ctx,
                    target.clone(),
                    MailAction::MoveTo(dest_label),
                ));
            }

            menu.separator().item(action_menu_item(
                "Move to Trash (#)",
                icons::trash(),
                &store_ctx,
                target,
                MailAction::Trash,
            ))
        })
}

impl Render for ThreadListView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let store = self.store.read(cx);
        let prefs = store.prefs().clone();
        let tokens = S2Tokens::from_prefs(window, &prefs);
        let folder_label = store.active_folder().label();
        let show_splits = *store.active_folder() == FolderKind::Inbox;
        let active_split = store.active_split();
        let active_filter = store.filter_mode();
        let active_sort = store.sort_mode();
        let active_group = store.group_mode();
        let active_range = store.time_range().clone();
        let checked_count = store.checked_count();
        let move_targets = (checked_count > 0).then(|| store.available_move_targets());
        let split_counts = show_splits.then(|| SplitKind::ALL.map(|s| (s, store.split_count(s))));
        let list_ver = store.list_version();
        let threads_snapshot = store.visible_threads();
        let thread_count = threads_snapshot.len();
        let header_h = tokens.date_header_height();
        let row_h = tokens.row_height();
        let row_h_bits = row_h.to_bits();
        let header_h_bits = header_h.to_bits();
        if self.cached_version != list_ver
            || self.cached_row_height_bits != row_h_bits
            || self.cached_header_height_bits != header_h_bits
            || self.cached_bundle_expand_version != self.bundle_expand_version
            || self.cached_group_mode != active_group
        {
            let built = build_list_entries(
                threads_snapshot,
                active_group,
                &self.expanded_bundles,
                header_h,
                row_h,
            );
            self.entries = built.entries;
            self.item_sizes = built.item_sizes;
            self.thread_to_entry = built.thread_to_entry;
            self.bundle_count = built.bundle_count;
            self.cached_version = list_ver;
            self.cached_row_height_bits = row_h_bits;
            self.cached_header_height_bits = header_h_bits;
            self.cached_bundle_expand_version = self.bundle_expand_version;
            self.cached_group_mode = active_group;
        }
        let item_sizes = self.item_sizes.clone();
        let has_query = !store.search_query().trim().is_empty();
        let is_syncing = store.is_syncing();
        let status_line = store.status_line().to_owned();
        let _ = store;

        let store_handle = self.store.clone();
        let list_entity = cx.entity();

        // Top search bar + live sync refresh button
        let search_row = toolbar_bar(&tokens)
            .gap(px(tokens.gap_peer()))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .h(px((28.0 * tokens.scale()).round()))
                    .px(px(tokens.pad_x()))
                    .rounded(px(RADIUS_PILL))
                    .border_1()
                    .border_color(tokens.border)
                    .bg(tokens.surface(SurfaceLayer::Layer1))
                    .flex()
                    .flex_row()
                    .items_center()
                    .gap(px(tokens.gap_peer()))
                    .child(icons::icon(icons::search(), 13.0, tokens.text_muted))
                    .child(
                        div().flex_1().min_w_0().child(
                            Input::new(&self.search_input)
                                .appearance(false)
                                .bordered(false)
                                .cleanable(true),
                        ),
                    ),
            )
            .child({
                let le = list_entity.clone();
                kit_btn(
                    "list-sync-now",
                    ButtonTone::Quiet,
                    Some(icons::refresh()),
                    if is_syncing { Some("Syncing") } else { None },
                    Some("Refresh active folder & Inbox now (Ctrl+R)"),
                )
                .xsmall()
                .selected(is_syncing)
                .on_click(move |_, _, cx| {
                    le.update(cx, |_, cx| cx.emit(ThreadListEvent::RequestSync));
                })
            });

        // Data-driven filter / semantic group / time-range / sort / layout toolbar
        let range_label = active_range.label();
        let range_active = active_range.is_active();
        let range_store = store_handle.clone();
        let range_entity = list_entity.clone();
        let active_range_menu = active_range.clone();
        let time_range_btn = kit_btn(
            "list-time-range",
            ButtonTone::Quiet,
            Some(icons::clock()),
            Some(&range_label),
            Some("Filter by time range"),
        )
        .xsmall()
        .selected(range_active || self.show_custom_range)
        .dropdown_caret(true)
        .dropdown_menu(move |mut menu, _window, _cx| {
            for preset in TimeRange::PRESETS {
                let sh = range_store.clone();
                let le = range_entity.clone();
                menu = menu.item(
                    PopupMenuItem::new(preset.label())
                        .checked(preset.matches_range(&active_range_menu))
                        .on_click(move |_, _, cx| {
                            le.update(cx, |v, cx| {
                                v.show_custom_range = false;
                                v.custom_range_error = None;
                                cx.notify();
                            });
                            sh.update(cx, |s, cx| {
                                s.set_time_range(preset.to_range());
                                cx.notify();
                            });
                        }),
                );
            }
            let le_custom = range_entity.clone();
            let is_custom = matches!(active_range_menu, TimeRange::Custom { .. });
            menu.separator().item(
                PopupMenuItem::new("Custom date range…")
                    .checked(is_custom)
                    .on_click(move |_, _, cx| {
                        le_custom.update(cx, |v, cx| {
                            v.show_custom_range = !v.show_custom_range;
                            v.custom_range_error = None;
                            cx.notify();
                        });
                    }),
            )
        });

        let group_btn = store_dropdown_btn(
            "list-group",
            icons::folder(),
            active_group.short_label(),
            "Group repetitive emails automatically by type with totals",
            active_group.is_bundled(),
            active_group,
            &GroupMode::ALL,
            GroupMode::label,
            store_handle.clone(),
            MailStore::set_group_mode,
        );

        let controls_row = div()
            .w_full()
            .min_h(px((30.0 * tokens.scale()).round()))
            .px(px(tokens.pad_x()))
            .py(px(2.0))
            .flex()
            .flex_row()
            .flex_wrap()
            .items_center()
            .justify_between()
            .gap(px(tokens.gap_bond()))
            .child(
                row_bond(&tokens)
                    .flex_wrap()
                    .child(store_dropdown_btn(
                        "list-filter",
                        icons::filter(),
                        active_filter.label(),
                        "Filter messages",
                        active_filter != FilterMode::All,
                        active_filter,
                        &FilterMode::ALL,
                        filter_menu_label,
                        store_handle.clone(),
                        MailStore::set_filter_mode,
                    ))
                    .child(group_btn)
                    .child(time_range_btn)
                    .when(!active_group.is_bundled(), |el| {
                        el.child(store_dropdown_btn(
                            "list-sort",
                            icons::sort(),
                            active_sort.label(),
                            "Sort order",
                            false,
                            active_sort,
                            &SortMode::ALL,
                            SortMode::label,
                            store_handle.clone(),
                            MailStore::set_sort_mode,
                        ))
                    }),
            )
            .child(store_dropdown_btn(
                "list-layout",
                icons::layout(),
                prefs.layout.label(),
                "Reading pane layout (F8)",
                false,
                prefs.layout,
                &LAYOUT_MODES,
                layout_menu_label,
                store_handle.clone(),
                MailStore::set_layout,
            ));

        let custom_range_bar = self.show_custom_range.then(|| {
            let le_apply = list_entity.clone();
            let le_clear = list_entity.clone();
            let sh_clear = store_handle.clone();
            div()
                .w_full()
                .px(px(tokens.pad_x()))
                .py(px(tokens.gap_peer()))
                .bg(tokens.surface(SurfaceLayer::Layer1))
                .flex()
                .flex_col()
                .gap(px(tokens.gap_bond()))
                .child(
                    div()
                        .w_full()
                        .flex()
                        .flex_row()
                        .flex_wrap()
                        .items_center()
                        .gap(px(tokens.gap_bond()))
                        .child(
                            div()
                                .flex_1()
                                .min_w(px(108.0))
                                .px(px(6.0))
                                .py(px(2.0))
                                .rounded(px(RADIUS_MD))
                                .bg(tokens.surface(SurfaceLayer::Layer2))
                                .border_1()
                                .border_color(tokens.border)
                                .child(
                                    Input::new(&self.range_from_input)
                                        .appearance(false)
                                        .bordered(false),
                                ),
                        )
                        .child(
                            div()
                                .text_size(px(tokens.text(TYPE_DETAIL)))
                                .text_color(tokens.text_muted)
                                .child("→"),
                        )
                        .child(
                            div()
                                .flex_1()
                                .min_w(px(108.0))
                                .px(px(6.0))
                                .py(px(2.0))
                                .rounded(px(RADIUS_MD))
                                .bg(tokens.surface(SurfaceLayer::Layer2))
                                .border_1()
                                .border_color(tokens.border)
                                .child(
                                    Input::new(&self.range_to_input)
                                        .appearance(false)
                                        .bordered(false),
                                ),
                        )
                        .child(
                            kit_btn(
                                "custom-range-apply",
                                ButtonTone::Accent,
                                Some(icons::check()),
                                Some("Apply"),
                                Some("Apply custom date range"),
                            )
                            .xsmall()
                            .on_click(move |_, _, cx| {
                                le_apply.update(cx, |v, cx| v.apply_custom_range(cx));
                            }),
                        )
                        .child(
                            kit_btn(
                                "custom-range-clear",
                                ButtonTone::Quiet,
                                Some(icons::close()),
                                None,
                                Some("Reset time range to All time"),
                            )
                            .xsmall()
                            .on_click(move |_, window, cx| {
                                le_clear.update(cx, |v, cx| {
                                    v.show_custom_range = false;
                                    v.custom_range_error = None;
                                    v.range_from_input
                                        .update(cx, |i, cx| i.set_value(String::new(), window, cx));
                                    v.range_to_input
                                        .update(cx, |i, cx| i.set_value(String::new(), window, cx));
                                    cx.notify();
                                });
                                sh_clear.update(cx, |s, cx| {
                                    s.set_time_range(TimeRange::AllTime);
                                    cx.notify();
                                });
                            }),
                        ),
                )
                .when_some(self.custom_range_error.clone(), |el, err| {
                    el.child(
                        div()
                            .text_size(px(tokens.text(TYPE_DETAIL)))
                            .text_color(tokens.negative)
                            .child(err),
                    )
                })
        });

        // Idiomatic pill TabBar for Inbox Splits
        let split_bar = split_counts.map(|split_counts| {
            let sh = store_handle.clone();
            let tabs = TabBar::new("inbox-split-tabs")
                .pill()
                .xsmall()
                .selected_index(active_split as usize)
                .on_click(move |&idx, _, cx| {
                    if let Some(split) = SplitKind::ALL.get(idx).copied() {
                        sh.update(cx, |s, cx| {
                            s.set_split(split);
                            cx.notify();
                        });
                    }
                })
                .children(split_counts.into_iter().map(|(split, split_count)| {
                    let short = split.label();
                    let label = if split == SplitKind::Screener && split_count > 0 {
                        if split_count > 99 {
                            format!("{short} 99+")
                        } else {
                            format!("{short} {split_count}")
                        }
                    } else {
                        short.to_owned()
                    };
                    Tab::new().label(label)
                }));

            div()
                .id("inbox-split-bar-scroll")
                .w_full()
                .px(px(tokens.pad_x()))
                .py(px(tokens.gap_bond()))
                .overflow_x_scroll()
                .child(tabs)
        });

        // Date-grouped variable-height virtualized thread list or empty state
        let body: AnyElement = if thread_count == 0 {
            let (title, subtitle) = if has_query || active_filter != FilterMode::All {
                (
                    "No matching conversations".to_owned(),
                    "Try a different search term or clear the active filter.".to_owned(),
                )
            } else {
                (
                    format!("{folder_label} is clear"),
                    "You're all caught up here.".to_owned(),
                )
            };
            empty_state(&tokens, icons::inbox(), &title, &subtitle).into_any_element()
        } else {
            v_virtual_list(
                cx.entity(),
                "thread-date-grouped-list",
                item_sizes,
                Self::render_entries,
            )
            .track_scroll(&self.scroll_handle)
            .size_full()
            .into_any_element()
        };

        // Mass Action / Bulk Relabel bar routed through MailAction + ActionTarget::Selection
        let bulk_bar = move_targets.map(|targets| {
            let sh_all = store_handle.clone();
            let sh_move = store_handle.clone();
            let sh_clear = store_handle.clone();
            let all_selected = thread_count > 0 && checked_count >= thread_count;

            let bulk_actions: [(&str, IconName, &str, MailAction); 5] = [
                (
                    "bulk-done",
                    icons::check(),
                    "Done — mark read & archive selected (E)",
                    MailAction::Archive,
                ),
                (
                    "bulk-mark-read",
                    icons::eye(),
                    "Mark selected read",
                    MailAction::SetRead(true),
                ),
                (
                    "bulk-mark-unread",
                    icons::eye_off(),
                    "Mark selected unread",
                    MailAction::SetRead(false),
                ),
                (
                    "bulk-star",
                    icons::star(),
                    "Star selected",
                    MailAction::SetStar(true),
                ),
                (
                    "bulk-trash",
                    icons::trash(),
                    "Trash selected",
                    MailAction::Trash,
                ),
            ];

            div()
                .w_full()
                .px(px(tokens.pad_x()))
                .py(px(tokens.gap_bond()))
                .bg(tokens.accent_soft)
                .flex()
                .flex_row()
                .flex_wrap()
                .items_center()
                .justify_between()
                .gap(px(tokens.gap_peer()))
                .child(
                    row_peer(&tokens)
                        .child(
                            kit_btn(
                                "bulk-select-all",
                                ButtonTone::Secondary,
                                Some(icons::check()),
                                Some(if all_selected { "All" } else { "Select All" }),
                                Some("Toggle select all visible (Ctrl+A)"),
                            )
                            .xsmall()
                            .selected(all_selected)
                            .on_click(move |_, _, cx| {
                                sh_all.update(cx, |s, cx| {
                                    s.select_all_visible();
                                    cx.notify();
                                });
                            }),
                        )
                        .child(
                            div()
                                .text_size(px(tokens.text(TYPE_DETAIL)))
                                .font_weight(WEIGHT_BOLD)
                                .text_color(tokens.text_primary)
                                .child(format!("{checked_count} selected")),
                        ),
                )
                .child(
                    div()
                        .flex()
                        .flex_row()
                        .flex_wrap()
                        .items_center()
                        .gap(px(tokens.gap_bond()))
                        // Move / Relabel dropdown
                        .child(
                            kit_btn(
                                "bulk-relabel-menu",
                                ButtonTone::Secondary,
                                Some(icons::folder()),
                                Some("Move / Relabel"),
                                Some("Move or relabel all selected threads"),
                            )
                            .xsmall()
                            .dropdown_caret(true)
                            .dropdown_menu(
                                move |mut menu, _window, _cx| {
                                    for dest in &targets {
                                        let dest_label = dest.label();
                                        menu = menu.item(action_menu_item(
                                            format!("Move to {dest_label}"),
                                            folder_menu_icon(dest),
                                            &sh_move,
                                            ActionTarget::Selection,
                                            MailAction::MoveTo(dest_label),
                                        ));
                                    }
                                    menu
                                },
                            ),
                        )
                        .child(hairline_v(&tokens))
                        .children(bulk_actions.into_iter().map(|(id, icon, tip, action)| {
                            action_btn(
                                id,
                                ButtonTone::Quiet,
                                icon,
                                None,
                                tip,
                                false,
                                &store_handle,
                                ActionTarget::Selection,
                                action,
                            )
                        }))
                        .child(
                            kit_btn(
                                "bulk-clear",
                                ButtonTone::Quiet,
                                Some(icons::close()),
                                None,
                                Some("Clear selection (Esc)"),
                            )
                            .xsmall()
                            .on_click(move |_, _, cx| {
                                sh_clear.update(cx, |s, cx| {
                                    s.clear_checked();
                                    cx.notify();
                                });
                            }),
                        ),
                )
        });

        let footer_summary = match (
            active_group.is_bundled() && self.bundle_count > 0,
            range_active,
        ) {
            (true, true) => format!(
                "{thread_count} threads · {} groups · {range_label}",
                self.bundle_count
            ),
            (true, false) => format!("{thread_count} threads · {} groups", self.bundle_count),
            (false, true) => format!("{thread_count} threads · {range_label}"),
            (false, false) => format!("{thread_count} threads"),
        };

        surface(&tokens, SurfaceLayer::Layer2)
            .size_full()
            .flex()
            .flex_col()
            .child(search_row)
            .child(hairline_h(&tokens))
            .child(controls_row)
            .when_some(custom_range_bar, |el, bar| {
                el.child(hairline_h(&tokens)).child(bar)
            })
            .when_some(bulk_bar, |el, bar| el.child(hairline_h(&tokens)).child(bar))
            .when_some(split_bar, |el, bar| {
                el.child(hairline_h(&tokens)).child(bar)
            })
            .child(hairline_h(&tokens))
            .child(div().flex_1().min_h_0().w_full().child(body))
            .when(!status_line.is_empty(), |el| {
                el.child(hairline_h(&tokens)).child(
                    div()
                        .w_full()
                        .h(px(26.0))
                        .px(px(tokens.pad_x()))
                        .flex()
                        .items_center()
                        .justify_between()
                        .gap(px(tokens.gap_group()))
                        .rounded(px(RADIUS_MD))
                        .text_size(px(TYPE_DETAIL))
                        .text_color(tokens.text_muted)
                        .child(div().min_w_0().truncate().child(status_line))
                        .child(div().flex_shrink_0().child(footer_summary)),
                )
            })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::store::triage::classify_email_type;

    fn sample_row(
        id: &str,
        sender: &str,
        email: &str,
        subject: &str,
        ts: i64,
        unread: bool,
    ) -> Arc<ThreadRow> {
        let (email_type_key, email_type_label) = classify_email_type(email, sender, subject);
        Arc::new(ThreadRow {
            id: id.into(),
            account_id: "1".into(),
            folder_id: "INBOX".into(),
            uid: 1,
            sender_name: sender.into(),
            sender_email: email.into(),
            recipients_label: "me@example.com".into(),
            subject: subject.into(),
            snippet: "snippet".into(),
            timestamp: "17:00".into(),
            unread,
            starred: false,
            has_attachments: false,
            message_count: 1,
            split: SplitKind::Updates,
            dmarc: DmarcStatus::Pass,
            snoozed_until: None,
            needs_reply: false,
            avatar_path: None,
            date_group: "Today".into(),
            timestamp_secs: ts,
            email_type_key,
            email_type_label,
        })
    }

    #[test]
    fn semantic_bundling_groups_by_count_and_expands_cleanly() {
        let threads = vec![
            sample_row(
                "p1",
                "Polar",
                "mail@notifications.polar.sh",
                "You've made a new sale ($0.00)!",
                1000,
                true,
            ),
            sample_row(
                "p2",
                "Polar",
                "mail@notifications.polar.sh",
                "You've made a new sale ($0.00)!",
                990,
                true,
            ),
            sample_row(
                "p3",
                "Polar",
                "mail@notifications.polar.sh",
                "You've made a new sale ($0.00)!",
                980,
                false,
            ),
            sample_row(
                "l1",
                "Loops",
                "loopsbot@mail.loops.so",
                "New contact added to Matari Audio",
                1010,
                true,
            ),
            sample_row(
                "l2",
                "Loops",
                "loopsbot@mail.loops.so",
                "New contact added to Matari Audio",
                970,
                false,
            ),
            sample_row(
                "paid1",
                "Polar",
                "mail@notifications.polar.sh",
                "You've made a new sale ($69.00)!",
                960,
                true,
            ),
            sample_row(
                "paid2",
                "Polar",
                "mail@notifications.polar.sh",
                "You've made a new sale ($24.90)!",
                950,
                false,
            ),
            sample_row(
                "solo",
                "David",
                "dmoz@bigpond.com",
                "thank you Matari Audio",
                1020,
                true,
            ),
        ];

        // ByTypeCount puts highest-volume bundle (Polar $0.00 = 3) first, then Loops (2) and Paid Polar (2)
        let expanded = HashSet::new();
        let built = build_list_entries(&threads, GroupMode::ByTypeCount, &expanded, 28.0, 64.0);
        assert_eq!(built.bundle_count, 3);
        assert_eq!(built.entries.len(), built.item_sizes.len());
        let bundle_counts: Vec<(String, usize, usize)> = built
            .entries
            .iter()
            .filter_map(|e| match e {
                ListEntry::Bundle(b) => Some((b.type_label.clone(), b.total_count, b.unread_count)),
                _ => None,
            })
            .collect();
        assert_eq!(
            bundle_counts,
            vec![
                ("You've made a new sale ($0.00)!".into(), 3, 2),
                ("New contact added to Matari Audio".into(), 2, 1),
                ("You've made a new sale ($…)!".into(), 2, 1),
            ]
        );
        // Collapsed bundles should not emit child Thread rows; only the 1 singleton emits a Thread row
        let thread_rows = built
            .entries
            .iter()
            .filter(|e| matches!(e, ListEntry::Thread { .. }))
            .count();
        assert_eq!(thread_rows, 1);

        // Expanding the Polar $0.00 bundle reveals its 3 indented child rows
        let polar_free_key = threads[0].email_type_key.clone();
        let mut expanded = HashSet::new();
        expanded.insert(polar_free_key);
        let built_exp = build_list_entries(&threads, GroupMode::ByTypeCount, &expanded, 28.0, 64.0);
        let indented_rows = built_exp
            .entries
            .iter()
            .filter(|e| matches!(e, ListEntry::Thread { indented: true, .. }))
            .count();
        assert_eq!(indented_rows, 3);
    }

    #[test]
    fn semantic_bundling_by_newest_orders_by_latest_timestamp() {
        let threads = vec![
            sample_row(
                "l1",
                "Loops",
                "loopsbot@mail.loops.so",
                "New contact added to Matari Audio",
                2000,
                true,
            ),
            sample_row(
                "l2",
                "Loops",
                "loopsbot@mail.loops.so",
                "New contact added to Matari Audio",
                1500,
                true,
            ),
            sample_row(
                "p1",
                "Polar",
                "mail@notifications.polar.sh",
                "You've made a new sale ($0.00)!",
                1800,
                true,
            ),
            sample_row(
                "p2",
                "Polar",
                "mail@notifications.polar.sh",
                "You've made a new sale ($0.00)!",
                1700,
                true,
            ),
            sample_row(
                "p3",
                "Polar",
                "mail@notifications.polar.sh",
                "You've made a new sale ($0.00)!",
                1600,
                true,
            ),
        ];
        let built = build_list_entries(
            &threads,
            GroupMode::ByTypeNewest,
            &HashSet::new(),
            28.0,
            64.0,
        );
        assert_eq!(built.bundle_count, 2);
        let senders: Vec<String> = built
            .entries
            .iter()
            .filter_map(|e| match e {
                ListEntry::Bundle(b) => Some(b.sender_name.clone()),
                _ => None,
            })
            .collect();
        assert_eq!(senders, vec!["Loops".to_owned(), "Polar".to_owned()]);
    }
}
