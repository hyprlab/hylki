//! Adaptive, compact Spectrum 2 thread list (`Layer2`) backed by `v_virtual_list`.
//!
//! Features unified grouping (`None` / `Sender` / `Type`), ordering (`Latest` / `Oldest` /
//! `Count`), separated group chevron disclosure vs. row lead activation, tri-state group
//! selection, frozen ordering during multi-select, exact virtual-size/layout agreement,
//! and visual-order keyboard and range-selection parity.

use gpui_kit::assets::IconName;
use std::collections::{HashMap, HashSet};
use std::ops::Range;
use std::path::PathBuf;
use std::rc::Rc;
use std::sync::Arc;

use gpui_kit::component::button::Button;
use gpui_kit::component::input::{Input, InputEvent, InputState};
use gpui_kit::component::menu::{ContextMenuExt as _, DropdownMenu as _, PopupMenuItem};
use gpui_kit::component::{Selectable as _, Sizable as _, VirtualListScrollHandle, v_virtual_list};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    AnyElement, App, AppContext as _, Context, ElementId, Entity, EventEmitter, FocusHandle,
    Focusable, InteractiveElement as _, IntoElement, KeyDownEvent, ParentElement as _, Pixels,
    Render, ScrollStrategy, SharedString, Size, StatefulInteractiveElement as _, Styled as _,
    Subscription, Window, div, px, size,
};

use crate::store::triage::{parse_date_range_bound, unix_now};
use crate::store::{
    ActionTarget, Density, DmarcStatus, FilterMode, FolderKind, GroupMode, LayoutMode, MailAction,
    MailStore, SnoozePreset, SortMode, SplitKind, ThreadRow, TimeRange,
};
use crate::ui::atoms::{
    date_group_header, empty_state, hairline_h, hairline_v, kbd_hint, kit_btn, pill_tag, row_bond,
    row_peer, sender_avatar, status_dot, surface,
};
use crate::ui::icons;
use crate::ui::tokens::{
    ButtonTone, RADIUS_PILL, S2Tokens, SurfaceLayer, TYPE_BODY_S, TYPE_DETAIL, TYPE_TITLE_S,
    WEIGHT_BOLD, WEIGHT_MEDIUM, WEIGHT_REGULAR,
};

/// List pane width threshold (at 100% scale) below which avatars and optional
/// preview snippets collapse first so sender, subject, and timestamp stay legible.
const COMPACT_PANE_WIDTH_BASE_PX: f32 = 300.0;

/// Fallback list pane width used before the virtual list reports painted bounds.
const DEFAULT_SPLIT_LIST_WIDTH_PX: f32 = 340.0;

/// Unified grouping dimension (`None` / `Sender` / `Type`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum ListGrouping {
    #[default]
    None,
    Sender,
    Type,
}

impl ListGrouping {
    const ALL: [Self; 3] = [Self::None, Self::Sender, Self::Type];

    const fn is_grouped(self) -> bool {
        !matches!(self, Self::None)
    }

    const fn label(self) -> &'static str {
        match self {
            Self::None => "No grouping",
            Self::Sender => "Group by sender",
            Self::Type => "Group by type",
        }
    }

    const fn short_label(self) -> &'static str {
        match self {
            Self::None => "Group: None",
            Self::Sender => "Group: Sender",
            Self::Type => "Group: Type",
        }
    }
}

/// Unified ordering dimension (`Latest activity` / `Oldest activity` / `Count`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum ListOrder {
    #[default]
    Latest,
    Oldest,
    Count,
}

impl ListOrder {
    const ALL: [Self; 3] = [Self::Latest, Self::Oldest, Self::Count];

    const fn label(self) -> &'static str {
        match self {
            Self::Latest => "Latest activity",
            Self::Oldest => "Oldest activity",
            Self::Count => "Count (groups)",
        }
    }

    const fn short_label(self) -> &'static str {
        match self {
            Self::Latest => "Latest",
            Self::Oldest => "Oldest",
            Self::Count => "Count",
        }
    }

    /// `Count` only applies when grouped; flat lists resolve `Count` to `Latest`.
    const fn effective(self, grouping: ListGrouping) -> Self {
        match (grouping, self) {
            (ListGrouping::None, Self::Count) => Self::Latest,
            (_, order) => order,
        }
    }
}

/// Tri-state checkbox indicator for grouped conversations.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum CheckState {
    Unchecked,
    Partial,
    AllChecked,
}

impl CheckState {
    fn from_counts(checked: usize, total: usize) -> Self {
        if checked == 0 || total == 0 {
            Self::Unchecked
        } else if checked >= total {
            Self::AllChecked
        } else {
            Self::Partial
        }
    }
}

/// Single source of truth for row geometry shared by `v_virtual_list` (`item_sizes`)
/// and row rendering (`.h(px(...))`, explicit line-box heights, and adaptive slots).
#[derive(Clone, Copy, Debug, PartialEq)]
struct ListRowMetrics {
    compact_width: bool,
    show_avatar: bool,
    show_snippet_line: bool,
    lead_gutter_w: f32,
    timestamp_w: f32,
    header_h: f32,
    thread_row_h: f32,
    bundle_row_h: f32,
    child_row_h: f32,
    line1_h: f32,
    line2_h: f32,
    line3_h: f32,
    line_gap: f32,
    pad_x: f32,
    pad_y: f32,
    avatar_sz: f32,
}

impl ListRowMetrics {
    fn compute(tokens: &S2Tokens, pane_width: f32) -> Self {
        let scale = tokens.scale();
        let compact_threshold = (COMPACT_PANE_WIDTH_BASE_PX * scale).round();
        let compact_width = pane_width > 0.0 && pane_width < compact_threshold;
        let show_avatar = !compact_width;
        let show_snippet_line = !matches!(tokens.density, Density::Compact) && !compact_width;

        let line1_h = (tokens.text(TYPE_TITLE_S) * 1.35).ceil();
        let line2_h = (tokens.text(TYPE_BODY_S) * 1.35).ceil();
        let line3_h = (tokens.text(TYPE_DETAIL) * 1.35).ceil();
        let line_gap = if matches!(tokens.density, Density::Compact) {
            2.0
        } else {
            3.0
        };
        let pad_y = tokens.pad_y();
        let pad_x = if compact_width {
            (tokens.pad_x() - 2.0).max(6.0)
        } else {
            tokens.pad_x()
        };
        let avatar_sz = tokens.avatar_row_size();
        let lead_gutter_w = (22.0 * scale).round();
        let timestamp_w = (54.0 * scale).round();
        let header_h = tokens.date_header_height();

        let two_line_h = (line1_h + line_gap + line2_h + pad_y * 2.0 + 1.0).ceil();
        let three_line_h =
            (line1_h + line_gap + line2_h + line_gap + line3_h + pad_y * 2.0 + 1.0).ceil();
        let avatar_floor = if show_avatar {
            (avatar_sz + pad_y * 2.0 + 1.0).ceil()
        } else {
            0.0
        };
        let content_h = if show_snippet_line {
            three_line_h
        } else {
            two_line_h
        };
        let thread_row_h = content_h.max(avatar_floor);
        let bundle_row_h = thread_row_h;
        let child_pad_y = (pad_y - 1.0).max(4.0);
        let child_row_h = (line1_h + line_gap + line2_h + child_pad_y * 2.0 + 1.0)
            .ceil()
            .min(thread_row_h);

        Self {
            compact_width,
            show_avatar,
            show_snippet_line,
            lead_gutter_w,
            timestamp_w,
            header_h,
            thread_row_h,
            bundle_row_h,
            child_row_h,
            line1_h,
            line2_h,
            line3_h,
            line_gap,
            pad_x,
            pad_y,
            avatar_sz,
        }
    }

    #[cfg(test)]
    fn height_for_entry(&self, entry: &ListEntry) -> f32 {
        match entry {
            ListEntry::Header { .. } => self.header_h,
            ListEntry::Bundle(_) => self.bundle_row_h,
            ListEntry::Thread { indented: true, .. } => self.child_row_h,
            ListEntry::Thread {
                indented: false, ..
            } => self.thread_row_h,
        }
    }
}

fn filter_menu_label(mode: &FilterMode) -> &'static str {
    match mode {
        FilterMode::Attachments => "Has attachments",
        other => other.label(),
    }
}

fn format_selected_conversations(count: usize) -> String {
    if count == 1 {
        "1 conversation selected".to_owned()
    } else {
        format!("{count} conversations selected")
    }
}

fn build_active_scope_parts(
    filter: FilterMode,
    range: &TimeRange,
    show_splits: bool,
    split: SplitKind,
    query: &str,
) -> Vec<String> {
    let mut parts = Vec::new();
    if filter != FilterMode::All {
        parts.push(filter_menu_label(&filter).to_owned());
    }
    if range.is_active() {
        parts.push(range.label());
    }
    if show_splits && split != SplitKind::All {
        parts.push(split.label().to_owned());
    }
    let trimmed = query.trim();
    if !trimmed.is_empty() {
        parts.push(format!("\"{trimmed}\""));
    }
    parts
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

fn display_sender(row: &ThreadRow) -> &str {
    if row.sender_name.trim().is_empty() {
        row.sender_email.as_str()
    } else {
        row.sender_name.as_str()
    }
}

fn normalized_sender_key(row: &ThreadRow) -> String {
    let email = row.sender_email.trim().to_ascii_lowercase();
    if !email.is_empty() {
        format!("sender::{email}")
    } else {
        format!("sender::{}", row.sender_name.trim().to_ascii_lowercase())
    }
}

fn normalized_type_key(row: &ThreadRow) -> String {
    if row.email_type_key.is_empty() {
        format!(
            "type::{}::{}",
            row.sender_email.trim().to_ascii_lowercase(),
            row.subject
        )
    } else {
        format!("type::{}", row.email_type_key)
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
    /// Namespaced group identifier (`"sender::..."` or `"type::..."`), distinct from thread IDs.
    key: String,
    /// Primary display title (sender name for Sender / single-sender Type; type label when multi-sender).
    title: String,
    /// Secondary subject / type line shown under `title`.
    subtitle: String,
    sender_name: String,
    sender_email: String,
    avatar_path: Option<PathBuf>,
    latest_timestamp: String,
    latest_snippet: String,
    latest_ts: i64,
    total_count: usize,
    unread_count: usize,
    /// True when conversations in this bundle come from more than one distinct sender.
    multi_sender: bool,
    /// Member indices into `visible_threads`, ordered newest-eligible first (`[0]` is the lead).
    thread_indices: Vec<usize>,
    expanded: bool,
}

#[derive(Clone, Debug)]
enum ListEntry {
    Header {
        label: String,
        count: usize,
    },
    Bundle(Box<BundleEntry>),
    Thread {
        idx: usize,
        indented: bool,
        show_child_sender: bool,
    },
}

struct BuiltListEntries {
    entries: Vec<ListEntry>,
    item_sizes: Rc<Vec<Size<Pixels>>>,
    thread_to_entry: Vec<usize>,
    bundle_count: usize,
    /// Stable top-level item keys in rendered order (used to freeze order while selecting).
    top_level_order: Vec<String>,
}

enum ClusterItem {
    Bundle(Box<BundleEntry>),
    Single {
        idx: usize,
        ts: i64,
        stable_key: String,
    },
}

impl ClusterItem {
    fn stable_key(&self) -> &str {
        match self {
            Self::Bundle(b) => &b.key,
            Self::Single { stable_key, .. } => stable_key,
        }
    }

    fn latest_ts(&self) -> i64 {
        match self {
            Self::Bundle(b) => b.latest_ts,
            Self::Single { ts, .. } => *ts,
        }
    }

    fn count(&self) -> usize {
        match self {
            Self::Bundle(b) => b.total_count,
            Self::Single { .. } => 1,
        }
    }
}

fn apply_frozen_order<T>(
    items: &mut [T],
    frozen_order: &[String],
    key_of: impl Fn(&T, &HashMap<&str, usize>) -> Option<usize>,
) {
    if frozen_order.is_empty() || items.len() < 2 {
        return;
    }
    let rank: HashMap<&str, usize> = frozen_order
        .iter()
        .enumerate()
        .map(|(i, k)| (k.as_str(), i))
        .collect();
    items.sort_by_cached_key(|item| key_of(item, &rank).unwrap_or(usize::MAX));
}

fn push_bundle_with_children(
    bundle: BundleEntry,
    entries: &mut Vec<ListEntry>,
    sizes: &mut Vec<Size<Pixels>>,
    thread_to_entry: &mut [usize],
    metrics: &ListRowMetrics,
) {
    let expanded = bundle.expanded;
    let multi_sender = bundle.multi_sender;
    let child_idxs = bundle.thread_indices.clone();
    let bundle_entry_idx = entries.len();
    entries.push(ListEntry::Bundle(Box::new(bundle)));
    sizes.push(size(px(1.0), px(metrics.bundle_row_h)));
    for idx in child_idxs {
        if expanded {
            thread_to_entry[idx] = entries.len();
            entries.push(ListEntry::Thread {
                idx,
                indented: true,
                show_child_sender: multi_sender,
            });
            sizes.push(size(px(1.0), px(metrics.child_row_h)));
        } else {
            thread_to_entry[idx] = bundle_entry_idx;
        }
    }
}

fn build_list_entries(
    threads: &[Arc<ThreadRow>],
    grouping: ListGrouping,
    order: ListOrder,
    expanded_bundles: &HashSet<String>,
    frozen_order: Option<&[String]>,
    metrics: &ListRowMetrics,
) -> BuiltListEntries {
    let effective_order = order.effective(grouping);
    let mut entries = Vec::with_capacity(threads.len() + 8);
    let mut sizes = Vec::with_capacity(threads.len() + 8);
    let mut thread_to_entry = vec![usize::MAX; threads.len()];
    let mut top_level_order = Vec::with_capacity(threads.len());

    // Keep pinned conversations explicit at the top across all grouping & ordering modes.
    let mut pinned_indices: Vec<usize> = Vec::new();
    let mut regular_indices: Vec<usize> = Vec::new();
    for (idx, row) in threads.iter().enumerate() {
        if row.date_group == "Pinned" {
            pinned_indices.push(idx);
        } else {
            regular_indices.push(idx);
        }
    }

    if !pinned_indices.is_empty() {
        if let Some(frozen) = frozen_order {
            apply_frozen_order(&mut pinned_indices, frozen, |&idx, rank| {
                rank.get(threads[idx].id.as_str()).copied()
            });
        }
        entries.push(ListEntry::Header {
            label: "Pinned".to_owned(),
            count: pinned_indices.len(),
        });
        sizes.push(size(px(1.0), px(metrics.header_h)));
        for idx in pinned_indices {
            top_level_order.push(threads[idx].id.clone());
            thread_to_entry[idx] = entries.len();
            entries.push(ListEntry::Thread {
                idx,
                indented: false,
                show_child_sender: false,
            });
            sizes.push(size(px(1.0), px(metrics.thread_row_h)));
        }
    }

    if !grouping.is_grouped() {
        if let Some(frozen) = frozen_order {
            apply_frozen_order(&mut regular_indices, frozen, |&idx, rank| {
                rank.get(threads[idx].id.as_str()).copied()
            });
        } else if effective_order == ListOrder::Oldest {
            regular_indices.sort_by(|&a, &b| {
                threads[a]
                    .timestamp_secs
                    .cmp(&threads[b].timestamp_secs)
                    .then_with(|| threads[a].id.cmp(&threads[b].id))
            });
        }

        let mut i = 0;
        while i < regular_indices.len() {
            let group = {
                let g = threads[regular_indices[i]].date_group.as_str();
                if g.is_empty() { "Earlier" } else { g }
            };
            let mut end = i + 1;
            while end < regular_indices.len() {
                let next_g = threads[regular_indices[end]].date_group.as_str();
                let next_group = if next_g.is_empty() { "Earlier" } else { next_g };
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
            sizes.push(size(px(1.0), px(metrics.header_h)));
            for &idx in &regular_indices[i..end] {
                top_level_order.push(threads[idx].id.clone());
                thread_to_entry[idx] = entries.len();
                entries.push(ListEntry::Thread {
                    idx,
                    indented: false,
                    show_child_sender: false,
                });
                sizes.push(size(px(1.0), px(metrics.thread_row_h)));
            }
            i = end;
        }
        return BuiltListEntries {
            entries,
            item_sizes: Rc::new(sizes),
            thread_to_entry,
            bundle_count: 0,
            top_level_order,
        };
    }

    // Build clusters for Sender or Type grouping from pre-filtered eligible threads.
    let mut key_to_slot: HashMap<String, usize> = HashMap::new();
    let mut clusters: Vec<(String, Vec<usize>)> = Vec::new();
    for idx in regular_indices {
        let row = &threads[idx];
        let key = match grouping {
            ListGrouping::Sender => normalized_sender_key(row),
            ListGrouping::Type => normalized_type_key(row),
            ListGrouping::None => unreachable!(),
        };
        if let Some(&slot) = key_to_slot.get(&key) {
            clusters[slot].1.push(idx);
        } else {
            let slot = clusters.len();
            key_to_slot.insert(key.clone(), slot);
            clusters.push((key, vec![idx]));
        }
    }

    let mut items: Vec<ClusterItem> = Vec::with_capacity(clusters.len());
    for (key, mut idxs) in clusters {
        // Order members newest-eligible first with a stable tie-breaker so `[0]` is always the lead.
        idxs.sort_by_key(|&idx| member_order(&threads[idx]));
        let lead = &threads[idxs[0]];
        if idxs.len() == 1 {
            items.push(ClusterItem::Single {
                idx: idxs[0],
                ts: lead.timestamp_secs,
                stable_key: format!("thread::{}", lead.id),
            });
            continue;
        }

        let unread_count = idxs.iter().filter(|&&i| threads[i].unread).count();
        let lead_sender_lower = lead.sender_email.trim().to_ascii_lowercase();
        let multi_sender = idxs
            .iter()
            .skip(1)
            .any(|&i| threads[i].sender_email.trim().to_ascii_lowercase() != lead_sender_lower);

        let sender_name = display_sender(lead).to_owned();
        let type_label = if lead.email_type_label.is_empty() {
            lead.subject.clone()
        } else {
            lead.email_type_label.clone()
        };

        let (title, subtitle) = match grouping {
            ListGrouping::Sender => (sender_name.clone(), lead.subject.clone()),
            ListGrouping::Type if multi_sender => {
                (type_label, format!("{sender_name} · {}", lead.subject))
            }
            ListGrouping::Type => (sender_name.clone(), type_label),
            ListGrouping::None => unreachable!(),
        };

        items.push(ClusterItem::Bundle(Box::new(BundleEntry {
            expanded: expanded_bundles.contains(&key),
            key,
            title,
            subtitle,
            sender_name,
            sender_email: lead.sender_email.clone(),
            avatar_path: lead.avatar_path.clone(),
            latest_timestamp: lead.timestamp.clone(),
            latest_snippet: lead.snippet.clone(),
            latest_ts: lead.timestamp_secs,
            total_count: idxs.len(),
            unread_count,
            multi_sender,
            thread_indices: idxs,
        })));
    }

    if let Some(frozen) = frozen_order {
        apply_frozen_order(&mut items, frozen, |item, rank| {
            rank.get(item.stable_key()).copied()
        });
    } else {
        match effective_order {
            ListOrder::Latest => {
                items.sort_by(|a, b| {
                    b.latest_ts()
                        .cmp(&a.latest_ts())
                        .then_with(|| a.stable_key().cmp(b.stable_key()))
                });
            }
            ListOrder::Oldest => {
                items.sort_by(|a, b| {
                    a.latest_ts()
                        .cmp(&b.latest_ts())
                        .then_with(|| a.stable_key().cmp(b.stable_key()))
                });
            }
            ListOrder::Count => {
                items.sort_by(|a, b| {
                    b.count()
                        .cmp(&a.count())
                        .then_with(|| b.latest_ts().cmp(&a.latest_ts()))
                        .then_with(|| a.stable_key().cmp(b.stable_key()))
                });
            }
        }
    }

    let bundle_count = items
        .iter()
        .filter(|item| matches!(item, ClusterItem::Bundle(_)))
        .count();

    // Count sorting already places every multi-message group ahead of singletons.
    // Add section headers at the boundaries without splitting and rebuilding the list.
    let sectioned = effective_order == ListOrder::Count && frozen_order.is_none();
    let singles = items.len() - bundle_count;
    if sectioned && bundle_count > 0 {
        let kind = if grouping == ListGrouping::Sender {
            "Senders"
        } else {
            "Email types"
        };
        entries.push(ListEntry::Header {
            label: format!("{kind} · {bundle_count} groups"),
            count: items
                .iter()
                .take(bundle_count)
                .map(ClusterItem::count)
                .sum(),
        });
        sizes.push(size(px(1.0), px(metrics.header_h)));
    }
    for (position, item) in items.into_iter().enumerate() {
        if sectioned && position == bundle_count {
            entries.push(ListEntry::Header {
                label: "Individual".to_owned(),
                count: singles,
            });
            sizes.push(size(px(1.0), px(metrics.header_h)));
        }
        match item {
            ClusterItem::Bundle(bundle) => {
                top_level_order.push(bundle.key.clone());
                push_bundle_with_children(
                    *bundle,
                    &mut entries,
                    &mut sizes,
                    &mut thread_to_entry,
                    metrics,
                );
            }
            ClusterItem::Single {
                idx, stable_key, ..
            } => {
                top_level_order.push(stable_key);
                thread_to_entry[idx] = entries.len();
                entries.push(ListEntry::Thread {
                    idx,
                    indented: false,
                    show_child_sender: false,
                });
                sizes.push(size(px(1.0), px(metrics.thread_row_h)));
            }
        }
    }

    BuiltListEntries {
        entries,
        item_sizes: Rc::new(sizes),
        thread_to_entry,
        bundle_count,
        top_level_order,
    }
}

/// Ordered visual navigation slots matching rendered rows (one entry per visible row;
/// collapsed groups occupy one slot anchored to their lead conversation).
fn visual_nav_items(entries: &[ListEntry]) -> Vec<(usize, usize)> {
    entries
        .iter()
        .enumerate()
        .filter_map(|(entry_idx, entry)| match entry {
            ListEntry::Thread { idx, .. } => Some((entry_idx, *idx)),
            ListEntry::Bundle(b) if !b.expanded => {
                b.thread_indices.first().map(|&idx| (entry_idx, idx))
            }
            _ => None,
        })
        .collect()
}

/// Compute visual-order thread IDs spanned by Shift+click between `anchor_id` and `target_id`.
/// When a collapsed bundle falls inside the range, all of its conversations are included.
fn visual_range_thread_ids(
    entries: &[ListEntry],
    threads: &[Arc<ThreadRow>],
    anchor_id: &str,
    target_id: &str,
) -> Vec<String> {
    let mut slots: Vec<Vec<String>> = Vec::new();
    for entry in entries {
        match entry {
            ListEntry::Thread { idx, .. } => {
                if let Some(t) = threads.get(*idx) {
                    slots.push(vec![t.id.clone()]);
                }
            }
            ListEntry::Bundle(b) if !b.expanded => {
                let ids: Vec<String> = b
                    .thread_indices
                    .iter()
                    .filter_map(|&idx| threads.get(idx).map(|t| t.id.clone()))
                    .collect();
                if !ids.is_empty() {
                    slots.push(ids);
                }
            }
            _ => {}
        }
    }
    let anchor_pos = slots
        .iter()
        .position(|ids| ids.iter().any(|id| id == anchor_id));
    let target_pos = slots
        .iter()
        .position(|ids| ids.iter().any(|id| id == target_id));
    let Some(t_pos) = target_pos else {
        return Vec::new();
    };
    let (lo, hi) = match anchor_pos {
        Some(a_pos) if a_pos <= t_pos => (a_pos, t_pos),
        Some(a_pos) => (t_pos, a_pos),
        None => (t_pos, t_pos),
    };
    let mut seen = HashSet::new();
    let mut out = Vec::new();
    for slot in &slots[lo..=hi] {
        for id in slot {
            if seen.insert(id.clone()) {
                out.push(id.clone());
            }
        }
    }
    out
}

/// Find the bundle key containing `thread_id` (along with whether it is currently expanded).
fn bundle_for_thread<'a>(
    entries: &'a [ListEntry],
    threads: &[Arc<ThreadRow>],
    thread_id: &str,
) -> Option<(usize, &'a BundleEntry)> {
    entries.iter().enumerate().find_map(|(entry_idx, entry)| {
        let ListEntry::Bundle(bundle) = entry else {
            return None;
        };
        let contains = bundle
            .thread_indices
            .iter()
            .any(|&idx| threads.get(idx).is_some_and(|t| t.id == thread_id));
        contains.then_some((entry_idx, bundle.as_ref()))
    })
}

/// Step to the previous/next conversation within the active thread's group without
/// changing group expansion state (enables reader-side group browsing).
fn step_group_member(
    entries: &[ListEntry],
    threads: &[Arc<ThreadRow>],
    current_thread_id: &str,
    delta: isize,
) -> Option<String> {
    let (_, bundle) = bundle_for_thread(entries, threads, current_thread_id)?;
    let pos = bundle
        .thread_indices
        .iter()
        .position(|&idx| threads.get(idx).is_some_and(|t| t.id == current_thread_id))?;
    let idx = *bundle.thread_indices.get(pos.checked_add_signed(delta)?)?;
    Some(threads.get(idx)?.id.clone())
}

// Focus mode can outlive the rendered list after sync. Compare only eligible
// members, using the same newest-first order (including ties) as the list.
fn adjacent_member(
    rows: &[Arc<ThreadRow>],
    grouping: ListGrouping,
    id: &str,
    delta: isize,
) -> Option<String> {
    let current = rows
        .iter()
        .find(|row| row.id == id && row.date_group != "Pinned")?;
    let key = match grouping {
        ListGrouping::Sender => normalized_sender_key,
        ListGrouping::Type => normalized_type_key,
        ListGrouping::None => return None,
    };
    let group = key(current);
    let members = rows
        .iter()
        .filter(|r| r.date_group != "Pinned" && key(r) == group);
    let neighbor = if delta < 0 {
        members
            .filter(|r| member_order(r) < member_order(current))
            .max_by_key(|r| member_order(r))
    } else {
        members
            .filter(|r| member_order(r) > member_order(current))
            .min_by_key(|r| member_order(r))
    };
    neighbor.map(|r| r.id.clone())
}

fn member_order(row: &ThreadRow) -> (std::cmp::Reverse<i64>, &str) {
    (std::cmp::Reverse(row.timestamp_secs), &row.id)
}

fn infer_grouping_order(
    store_group: GroupMode,
    store_sort: SortMode,
    current_order: ListOrder,
) -> (ListGrouping, ListOrder) {
    match store_group {
        GroupMode::ByTypeCount => (ListGrouping::Type, ListOrder::Count),
        GroupMode::ByTypeNewest => {
            let order = match current_order {
                ListOrder::Count => ListOrder::Latest,
                other => other,
            };
            (ListGrouping::Type, order)
        }
        GroupMode::None => match store_sort {
            SortMode::GroupBySender => (ListGrouping::Sender, current_order),
            SortMode::Newest | SortMode::UnreadFirst => (
                ListGrouping::None,
                current_order.effective(ListGrouping::None),
            ),
        },
    }
}

pub struct ThreadListView {
    store: Entity<MailStore>,
    focus_handle: FocusHandle,
    search_input: Entity<InputState>,
    range_from_input: Entity<InputState>,
    range_to_input: Entity<InputState>,
    show_custom_range: bool,
    custom_range_error: Option<String>,
    list_grouping: ListGrouping,
    list_order: ListOrder,
    last_store_modes: (GroupMode, SortMode),
    expanded_bundles: HashSet<String>,
    bundle_expand_version: u64,
    cached_bundle_expand_version: u64,
    cached_grouping: ListGrouping,
    cached_order: ListOrder,
    bundle_count: usize,
    scroll_handle: VirtualListScrollHandle,
    cached_version: u64,
    cached_metrics: Option<ListRowMetrics>,
    entries: Vec<ListEntry>,
    item_sizes: Rc<Vec<Size<Pixels>>>,
    thread_to_entry: Vec<usize>,
    top_level_order: Vec<String>,
    /// Snapshot of top-level item keys frozen while `checked_count > 0` so rows never jump.
    frozen_order: Option<Vec<String>>,
    /// Anchor thread ID in visual order for Shift+click range selection.
    last_check_anchor: Option<String>,
    _subscriptions: Vec<Subscription>,
}

impl EventEmitter<ThreadListEvent> for ThreadListView {}

impl Focusable for ThreadListView {
    fn focus_handle(&self, _cx: &App) -> FocusHandle {
        self.focus_handle.clone()
    }
}

impl ThreadListView {
    pub fn new(store: Entity<MailStore>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let focus_handle = cx.focus_handle();
        let (initial_q, initial_group, initial_sort) = {
            let s = store.read(cx);
            (s.search_query().to_owned(), s.group_mode(), s.sort_mode())
        };
        let (list_grouping, list_order) =
            infer_grouping_order(initial_group, initial_sort, ListOrder::Latest);

        let search_input = cx.new(|cx| {
            InputState::new(window, cx)
                .placeholder("Search mail…")
                .clean_on_escape()
                .default_value(initial_q)
        });
        let range_from_input = cx.new(|cx| {
            InputState::new(window, cx)
                .placeholder("From (YYYY-MM-DD or 7d)")
                .clean_on_escape()
        });
        let range_to_input = cx.new(|cx| {
            InputState::new(window, cx)
                .placeholder("To (today or YYYY-MM-DD)")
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
            focus_handle,
            search_input,
            range_from_input,
            range_to_input,
            show_custom_range: false,
            custom_range_error: None,
            list_grouping,
            list_order,
            last_store_modes: (initial_group, initial_sort),
            expanded_bundles: HashSet::new(),
            bundle_expand_version: 0,
            cached_bundle_expand_version: u64::MAX,
            cached_grouping: list_grouping,
            cached_order: list_order,
            bundle_count: 0,
            scroll_handle: VirtualListScrollHandle::new(),
            cached_version: u64::MAX,
            cached_metrics: None,
            entries: Vec::new(),
            item_sizes: Rc::new(Vec::new()),
            thread_to_entry: Vec::new(),
            top_level_order: Vec::new(),
            frozen_order: None,
            last_check_anchor: None,
            _subscriptions: vec![sub_input, sub_from, sub_to, sub_store],
        }
    }

    fn any_input_focused(&self, window: &Window, cx: &App) -> bool {
        self.search_input.focus_handle(cx).is_focused(window)
            || self.range_from_input.focus_handle(cx).is_focused(window)
            || self.range_to_input.focus_handle(cx).is_focused(window)
    }

    fn set_grouping(&mut self, grouping: ListGrouping, cx: &mut Context<Self>) {
        let next_order = self.list_order.effective(grouping);
        self.list_grouping = grouping;
        self.list_order = next_order;
        self.frozen_order = None;
        self.bundle_expand_version = self.bundle_expand_version.wrapping_add(1);

        let (target_group, target_sort) = match (grouping, next_order) {
            (ListGrouping::None, _) => (GroupMode::None, Some(SortMode::Newest)),
            (ListGrouping::Sender, _) => (GroupMode::None, Some(SortMode::GroupBySender)),
            (ListGrouping::Type, ListOrder::Count) => {
                (GroupMode::ByTypeCount, Some(SortMode::Newest))
            }
            (ListGrouping::Type, _) => (GroupMode::ByTypeNewest, Some(SortMode::Newest)),
        };

        self.store.update(cx, |s, cx| {
            s.set_group_mode(target_group);
            if let Some(sort) = target_sort {
                let keep_unread_first = grouping == ListGrouping::None
                    && s.sort_mode() == SortMode::UnreadFirst
                    && next_order == ListOrder::Latest;
                if !keep_unread_first {
                    s.set_sort_mode(sort);
                }
            }
            cx.notify();
        });
        let s = self.store.read(cx);
        self.last_store_modes = (s.group_mode(), s.sort_mode());
        cx.notify();
    }

    fn set_order(&mut self, order: ListOrder, cx: &mut Context<Self>) {
        let effective = order.effective(self.list_grouping);
        self.list_order = effective;
        self.frozen_order = None;
        self.bundle_expand_version = self.bundle_expand_version.wrapping_add(1);

        if self.list_grouping == ListGrouping::Type {
            let target = if effective == ListOrder::Count {
                GroupMode::ByTypeCount
            } else {
                GroupMode::ByTypeNewest
            };
            self.store.update(cx, |s, cx| {
                s.set_group_mode(target);
                cx.notify();
            });
        }
        let s = self.store.read(cx);
        self.last_store_modes = (s.group_mode(), s.sort_mode());
        cx.notify();
    }

    fn toggle_bundle(&mut self, key: String, cx: &mut Context<Self>) {
        if !self.expanded_bundles.remove(&key) {
            self.expanded_bundles.insert(key);
        }
        self.bundle_expand_version = self.bundle_expand_version.wrapping_add(1);
        cx.notify();
    }

    fn open_thread(&mut self, tid: String, window: &mut Window, cx: &mut Context<Self>) {
        window.focus(&self.focus_handle, cx);
        self.store.update(cx, |s, cx| {
            s.select_thread(Some(tid.clone()));
            cx.notify();
        });
        cx.emit(ThreadListEvent::OpenThread(tid));
    }

    fn toggle_check_single(&mut self, tid: &str, cx: &mut Context<Self>) {
        self.capture_frozen_order_if_needed(cx);
        let becoming_checked = !self.store.read(cx).is_checked(tid);
        if becoming_checked {
            self.last_check_anchor = Some(tid.to_owned());
        }
        self.store.update(cx, |s, cx| {
            s.toggle_check_thread(tid);
            cx.notify();
        });
    }

    fn toggle_check_group(&mut self, ids: &[String], label: &str, cx: &mut Context<Self>) {
        if ids.is_empty() {
            return;
        }
        self.capture_frozen_order_if_needed(cx);
        let all_checked = {
            let store = self.store.read(cx);
            ids.iter().all(|id| store.is_checked(id))
        };
        if all_checked {
            self.store.update(cx, |s, cx| {
                for id in ids {
                    if s.is_checked(id) {
                        s.toggle_check_thread(id);
                    }
                }
                cx.notify();
            });
        } else {
            self.last_check_anchor = ids.last().cloned();
            self.store.update(cx, |s, cx| {
                s.select_threads_checked(ids, label);
                cx.notify();
            });
        }
    }

    fn check_visual_range_to(&mut self, target_id: &str, cx: &mut Context<Self>) {
        self.capture_frozen_order_if_needed(cx);
        let anchor = self.last_check_anchor.clone();
        let range_ids = {
            let store = self.store.read(cx);
            let threads = store.visible_threads();
            match anchor.as_deref() {
                Some(a) => visual_range_thread_ids(&self.entries, threads, a, target_id),
                None => visual_range_thread_ids(&self.entries, threads, target_id, target_id),
            }
        };
        if range_ids.is_empty() {
            self.toggle_check_single(target_id, cx);
            return;
        }
        self.last_check_anchor = Some(target_id.to_owned());
        self.store.update(cx, |s, cx| {
            s.select_threads_checked(&range_ids, "selection range");
            cx.notify();
        });
    }

    fn capture_frozen_order_if_needed(&mut self, cx: &Context<Self>) {
        if self.frozen_order.is_none()
            && self.store.read(cx).checked_count() == 0
            && !self.top_level_order.is_empty()
        {
            self.frozen_order = Some(self.top_level_order.clone());
        }
    }

    fn clear_all_filters(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.show_custom_range = false;
        self.custom_range_error = None;
        self.search_input
            .update(cx, |i, cx| i.set_value(String::new(), window, cx));
        self.range_from_input
            .update(cx, |i, cx| i.set_value(String::new(), window, cx));
        self.range_to_input
            .update(cx, |i, cx| i.set_value(String::new(), window, cx));
        self.store.update(cx, |s, cx| {
            s.set_filter_mode(FilterMode::All);
            s.set_time_range(TimeRange::AllTime);
            s.set_split(SplitKind::All);
            s.set_search_query(String::new());
            cx.notify();
        });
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

    /// Navigate conversations in exact rendered visual order across all grouping and
    /// ordering modes (`None` / `Sender` / `Type` × `Latest` / `Oldest` / `Count`).
    pub fn move_visual_selection(&mut self, delta: isize, cx: &mut Context<Self>) -> bool {
        if self.entries.is_empty() {
            return false;
        }
        let ordered = visual_nav_items(&self.entries);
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

    /// Expand the collapsed group containing the active selection (Right arrow disclosure).
    #[allow(dead_code)]
    pub fn expand_selected_group(&mut self, cx: &mut Context<Self>) -> bool {
        let key_to_expand = {
            let store = self.store.read(cx);
            let Some(sel) = store.selected_thread_id() else {
                return false;
            };
            bundle_for_thread(&self.entries, store.visible_threads(), sel)
                .filter(|(_, b)| !b.expanded)
                .map(|(_, b)| b.key.clone())
        };
        let Some(key) = key_to_expand else {
            return false;
        };
        self.expanded_bundles.insert(key);
        self.bundle_expand_version = self.bundle_expand_version.wrapping_add(1);
        cx.notify();
        true
    }

    /// Collapse the expanded group containing the active selection (Left arrow disclosure).
    #[allow(dead_code)]
    pub fn collapse_selected_group(&mut self, cx: &mut Context<Self>) -> bool {
        let target = {
            let store = self.store.read(cx);
            let Some(sel) = store.selected_thread_id() else {
                return false;
            };
            bundle_for_thread(&self.entries, store.visible_threads(), sel)
                .filter(|(_, b)| b.expanded)
                .map(|(entry_idx, b)| (entry_idx, b.key.clone()))
        };
        let Some((entry_idx, key)) = target else {
            return false;
        };
        self.expanded_bundles.remove(&key);
        self.bundle_expand_version = self.bundle_expand_version.wrapping_add(1);
        self.scroll_handle
            .scroll_to_item(entry_idx, ScrollStrategy::Nearest);
        cx.notify();
        true
    }

    /// Open the selected conversation (or a collapsed group's latest eligible conversation)
    /// without changing group disclosure.
    #[allow(dead_code)]
    pub fn activate_selected(&mut self, cx: &mut Context<Self>) -> bool {
        let lead_id = {
            let store = self.store.read(cx);
            let Some(sel) = store.selected_thread_id() else {
                return false;
            };
            let threads = store.visible_threads();
            if let Some((_, bundle)) = bundle_for_thread(&self.entries, threads, sel)
                && !bundle.expanded
            {
                bundle
                    .thread_indices
                    .first()
                    .and_then(|&idx| threads.get(idx).map(|t| t.id.clone()))
            } else {
                Some(sel.to_owned())
            }
        };
        let Some(tid) = lead_id else {
            return false;
        };
        self.store.update(cx, |s, cx| {
            s.select_thread(Some(tid.clone()));
            cx.notify();
        });
        cx.emit(ThreadListEvent::OpenThread(tid));
        true
    }

    pub fn group_neighbor(&self, store: &MailStore, delta: isize) -> Option<String> {
        let (grouping, _) =
            infer_grouping_order(store.group_mode(), store.sort_mode(), self.list_order);
        if !grouping.is_grouped() {
            return None;
        }
        let rows = store.visible_threads();
        let current = store.selected_thread_id()?;
        if self.cached_version == store.list_version() && self.cached_grouping == grouping {
            return step_group_member(&self.entries, rows, current, delta);
        }
        adjacent_member(rows, grouping, current, delta)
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

    fn on_key_down(&mut self, ev: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        if self.any_input_focused(window, cx) {
            return;
        }
        let mods = &ev.keystroke.modifiers;
        if mods.control || mods.alt || mods.platform {
            return;
        }
        match ev.keystroke.key.as_str() {
            "right" => {
                if self.expand_selected_group(cx) {
                    cx.stop_propagation();
                }
            }
            "left" => {
                if self.collapse_selected_group(cx) {
                    cx.stop_propagation();
                }
            }
            "space" => {
                let target = {
                    let store = self.store.read(cx);
                    let Some(sel) = store.selected_thread_id() else {
                        return;
                    };
                    let threads = store.visible_threads();
                    if let Some((_, bundle)) = bundle_for_thread(&self.entries, threads, sel)
                        && !bundle.expanded
                    {
                        let ids: Vec<String> = bundle
                            .thread_indices
                            .iter()
                            .filter_map(|&idx| threads.get(idx).map(|t| t.id.clone()))
                            .collect();
                        Some((ids, bundle.title.clone()))
                    } else {
                        Some((vec![sel.to_owned()], String::new()))
                    }
                };
                if let Some((ids, label)) = target {
                    if ids.len() > 1 {
                        self.toggle_check_group(&ids, &label, cx);
                    } else if let Some(tid) = ids.first() {
                        self.toggle_check_single(tid, cx);
                    }
                    cx.stop_propagation();
                }
            }
            _ => {}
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
        let metrics = self
            .cached_metrics
            .unwrap_or_else(|| ListRowMetrics::compute(&tokens, DEFAULT_SPLIT_LIST_WIDTH_PX));
        let selected_id = store.selected_thread_id();
        let is_screener = store.active_split() == SplitKind::Screener;
        let any_checked = store.checked_count() > 0;
        let list_focused = self.focus_handle.is_focused(window);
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
                        let lead_id = thread_ids.first().cloned().unwrap_or_default();
                        let checked_in_bundle =
                            thread_ids.iter().filter(|id| store.is_checked(id)).count();
                        let check_state =
                            CheckState::from_counts(checked_in_bundle, thread_ids.len());
                        let contains_selected = !bundle.expanded
                            && selected_id.is_some_and(|sel| thread_ids.iter().any(|id| id == sel));
                        Some(
                            render_bundle_row(
                                entry_idx,
                                bundle,
                                lead_id,
                                contains_selected,
                                list_focused,
                                check_state,
                                any_checked,
                                thread_ids,
                                Rc::clone(&move_targets),
                                &tokens,
                                &metrics,
                                store_handle.clone(),
                                list_entity.clone(),
                            )
                            .into_any_element(),
                        )
                    }
                    ListEntry::Thread {
                        idx: thread_idx,
                        indented,
                        show_child_sender,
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
                                *show_child_sender,
                                selected,
                                list_focused,
                                checked,
                                pinned,
                                is_vip,
                                any_checked,
                                is_screener,
                                Rc::clone(&move_targets),
                                &tokens,
                                &metrics,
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
    lead_id: String,
    contains_selected: bool,
    list_focused: bool,
    check_state: CheckState,
    any_checked: bool,
    thread_ids: Vec<String>,
    move_targets: Rc<[FolderKind]>,
    tokens: &S2Tokens,
    metrics: &ListRowMetrics,
    store: Entity<MailStore>,
    list_entity: Entity<ThreadListView>,
) -> impl IntoElement {
    let hover_bg = tokens.hover_bg;
    let group_name: SharedString = format!("bundle-row-{entry_idx}").into();
    let toggle_key = bundle.key.clone();
    let toggle_key_ctx = bundle.key.clone();
    let list_toggle = list_entity.clone();
    let list_open = list_entity.clone();
    let list_open_ctx = list_entity.clone();
    let list_toggle_ctx = list_entity.clone();
    let list_check = list_entity.clone();
    let list_check_quick = list_entity.clone();
    let list_check_ctx = list_entity.clone();

    let target = ActionTarget::Threads(thread_ids.clone());
    let bundle_label_sel = if bundle.subtitle.is_empty() || bundle.subtitle == bundle.title {
        bundle.title.clone()
    } else {
        format!("{} · {}", bundle.title, bundle.subtitle)
    };
    let all_checked = check_state == CheckState::AllChecked;
    let mark_read_next = bundle.unread_count > 0;

    // Hover quick-actions overlay the trailing slot cleanly without shifting text.
    let quick_actions = {
        let ids_sel = thread_ids.clone();
        let label_sel = bundle_label_sel.clone();
        div()
            .invisible()
            .group_hover(group_name.clone(), |s| s.visible())
            .absolute()
            .right(px(metrics.pad_x))
            .top_0()
            .bottom_0()
            .flex()
            .items_center()
            .child(
                row_bond(tokens)
                    .px(px(tokens.gap_bond()))
                    .py(px(2.0))
                    .rounded(px(tokens.radius_md()))
                    .bg(tokens.surface(SurfaceLayer::Elevated))
                    .border_1()
                    .border_color(tokens.border)
                    .shadow(tokens.shadow_elevated())
                    .child(action_btn(
                        ("bundle-done", entry_idx),
                        ButtonTone::Quiet,
                        IconName::Check,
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
                        if mark_read_next {
                            IconName::Eye
                        } else {
                            IconName::EyeOff
                        },
                        None,
                        if mark_read_next {
                            "Mark all read in group"
                        } else {
                            "Mark all unread in group"
                        },
                        false,
                        &store,
                        target.clone(),
                        MailAction::SetRead(mark_read_next),
                    ))
                    .child(
                        kit_btn(
                            ("bundle-select", entry_idx),
                            ButtonTone::Quiet,
                            Some(IconName::ShieldCheck),
                            None,
                            Some(if all_checked {
                                "Deselect all conversations in group"
                            } else {
                                "Select all conversations in group"
                            }),
                        )
                        .xsmall()
                        .selected(check_state != CheckState::Unchecked)
                        .on_click(move |_, _, cx| {
                            cx.stop_propagation();
                            list_check_quick.update(cx, |v, cx| {
                                v.toggle_check_group(&ids_sel, &label_sel, cx);
                            });
                        }),
                    )
                    .child(action_btn(
                        ("bundle-trash", entry_idx),
                        ButtonTone::Quiet,
                        IconName::Trash,
                        None,
                        "Move all in group to Trash",
                        false,
                        &store,
                        target.clone(),
                        MailAction::Trash,
                    )),
            )
    };

    let row_bg = if all_checked {
        tokens.accent_soft
    } else if contains_selected {
        tokens.selected_bg
    } else if bundle.expanded {
        tokens.surface(SurfaceLayer::Layer1)
    } else {
        tokens.surface(SurfaceLayer::Layer2)
    };

    let is_keyboard_focused = contains_selected && list_focused;

    // Leading disclosure chevron button: ONLY toggles expansion, never activates a thread.
    let chevron_btn = div()
        .id(("bundle-toggle", entry_idx))
        .w(px(metrics.lead_gutter_w))
        .h(px((metrics.bundle_row_h - 8.0).max(24.0)))
        .flex_shrink_0()
        .rounded(px(tokens.radius_sm()))
        .flex()
        .items_center()
        .justify_center()
        .cursor_pointer()
        .hover(move |s| s.bg(hover_bg))
        .on_click(move |_, window, cx| {
            cx.stop_propagation();
            let key = toggle_key.clone();
            list_toggle.update(cx, |view, cx| {
                window.focus(&view.focus_handle, cx);
                view.toggle_bundle(key, cx);
            });
        })
        .child(icons::icon(
            if bundle.expanded {
                IconName::ChevronDown
            } else {
                IconName::ChevronRight
            },
            13.0,
            if bundle.unread_count > 0 {
                tokens.text_primary
            } else {
                tokens.text_muted
            },
        ));

    // Optional avatar <-> tri-state checkbox morph slot.
    let show_avatar_slot =
        metrics.show_avatar || check_state != CheckState::Unchecked || any_checked;
    let avatar_checkbox_slot = show_avatar_slot.then(|| {
        let avatar_sz = if metrics.show_avatar {
            metrics.avatar_sz
        } else {
            18.0
        };
        let avatar_group: SharedString = format!("bundle-avatar-{entry_idx}").into();
        let show_checkbox_always = check_state != CheckState::Unchecked || any_checked;
        let ids_cb = thread_ids.clone();
        let lbl_cb = bundle_label_sel.clone();
        let lead_shift = lead_id.clone();
        div()
            .id(("bundle-check", entry_idx))
            .group(avatar_group.clone())
            .relative()
            .w(px(avatar_sz))
            .h(px(avatar_sz))
            .flex_shrink_0()
            .cursor_pointer()
            .on_click(move |ev, _, cx| {
                cx.stop_propagation();
                if ev.modifiers().shift {
                    list_check.update(cx, |v, cx| v.check_visual_range_to(&lead_shift, cx));
                } else {
                    list_check.update(cx, |v, cx| v.toggle_check_group(&ids_cb, &lbl_cb, cx));
                }
            })
            .when(metrics.show_avatar, |el| {
                el.child(
                    div()
                        .w_full()
                        .h_full()
                        .when(show_checkbox_always, |d| d.opacity(0.0))
                        .when(!show_checkbox_always, |d| {
                            d.group_hover(avatar_group.clone(), |s| s.opacity(0.0))
                        })
                        .child(sender_avatar(
                            tokens,
                            &bundle.sender_name,
                            &bundle.sender_email,
                            bundle.avatar_path.as_deref(),
                            avatar_sz,
                        )),
                )
            })
            .child(
                div()
                    .absolute()
                    .inset_0()
                    .rounded(px(RADIUS_PILL))
                    .bg(if check_state == CheckState::AllChecked {
                        tokens.accent
                    } else {
                        tokens.surface(SurfaceLayer::Layer2)
                    })
                    .border_1()
                    .border_color(if check_state != CheckState::Unchecked {
                        tokens.accent
                    } else {
                        tokens.border_strong
                    })
                    .flex()
                    .items_center()
                    .justify_center()
                    .when(!show_checkbox_always, |d| {
                        d.opacity(0.0)
                            .group_hover(avatar_group.clone(), |s| s.opacity(1.0))
                    })
                    .when(check_state == CheckState::AllChecked, |d| {
                        d.child(icons::icon(IconName::Check, 12.0, tokens.on_accent))
                    })
                    .when(check_state == CheckState::Partial, |d| {
                        d.child(
                            div()
                                .w(px(8.0))
                                .h(px(2.0))
                                .rounded(px(RADIUS_PILL))
                                .bg(tokens.accent),
                        )
                    }),
            )
    });

    let count_badge = pill_tag(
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
    );

    let store_ctx = store;
    let ids_ctx = thread_ids.clone();
    let label_ctx = bundle_label_sel.clone();
    let move_targets_ctx = move_targets;
    let lead_click = lead_id.clone();
    let lead_ctx = lead_id;
    let ids_ctrl = thread_ids;
    let label_ctrl = bundle_label_sel;
    let expanded_ctx = bundle.expanded;
    let title_color = if contains_selected {
        tokens.selected_fg
    } else {
        tokens.text_primary
    };

    div()
        .id(("bundle-row", entry_idx))
        .group(group_name)
        .relative()
        .w_full()
        .h(px(metrics.bundle_row_h))
        .pl(px((metrics.pad_x - 4.0).max(2.0)))
        .pr(px(metrics.pad_x))
        .py(px(metrics.pad_y))
        .bg(row_bg)
        .border_b_1()
        .border_color(tokens.border)
        .when(is_keyboard_focused, |el| {
            el.border_2().border_color(tokens.accent)
        })
        .flex()
        .flex_row()
        .items_center()
        .gap(px(tokens.gap_peer()))
        .cursor_pointer()
        .when(!contains_selected && !all_checked, |el| {
            el.hover(move |s| s.bg(hover_bg))
        })
        // Clicking the group row opens ONLY the newest eligible conversation (lead),
        // without changing disclosure. Shift/Ctrl perform visual range/group selection.
        .on_click(move |ev, window, cx| {
            if ev.modifiers().shift {
                list_open.update(cx, |v, cx| v.check_visual_range_to(&lead_click, cx));
                return;
            }
            if ev.modifiers().control || ev.modifiers().platform {
                list_open.update(cx, |v, cx| v.toggle_check_group(&ids_ctrl, &label_ctrl, cx));
                return;
            }
            if !lead_click.is_empty() {
                let tid = lead_click.clone();
                list_open.update(cx, |v, cx| v.open_thread(tid, window, cx));
            }
        })
        .child(chevron_btn)
        .when_some(avatar_checkbox_slot, |el, slot| el.child(slot))
        .child(
            div()
                .flex_1()
                .min_w_0()
                .flex()
                .flex_col()
                .gap(px(metrics.line_gap))
                // Line 1: Group title + single count badge + reserved timestamp column
                .child(
                    div()
                        .w_full()
                        .h(px(metrics.line1_h))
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
                                        .line_height(px(metrics.line1_h))
                                        .font_weight(if bundle.unread_count > 0 {
                                            WEIGHT_BOLD
                                        } else {
                                            WEIGHT_MEDIUM
                                        })
                                        .text_color(title_color)
                                        .child(bundle.title.clone()),
                                )
                                .child(count_badge),
                        )
                        .child(
                            div()
                                .w(px(metrics.timestamp_w))
                                .flex_shrink_0()
                                .text_right()
                                .truncate()
                                .text_size(px(tokens.text(TYPE_DETAIL)))
                                .line_height(px(metrics.line1_h))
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
                // Line 2: Latest subject / type subtitle
                .child(
                    div()
                        .w_full()
                        .h(px(metrics.line2_h))
                        .min_w_0()
                        .truncate()
                        .text_size(px(tokens.text(TYPE_BODY_S)))
                        .line_height(px(metrics.line2_h))
                        .font_weight(if bundle.unread_count > 0 {
                            WEIGHT_MEDIUM
                        } else {
                            WEIGHT_REGULAR
                        })
                        .text_color(if contains_selected {
                            tokens.selected_fg
                        } else {
                            tokens.text_primary
                        })
                        .child(bundle.subtitle.clone()),
                )
                // Line 3: Optional preview snippet (omitted at compact density or narrow width)
                .when(metrics.show_snippet_line, |el| {
                    el.child(
                        div()
                            .w_full()
                            .h(px(metrics.line3_h))
                            .min_w_0()
                            .truncate()
                            .text_size(px(tokens.text(TYPE_DETAIL)))
                            .line_height(px(metrics.line3_h))
                            .text_color(tokens.text_muted)
                            .child(bundle.latest_snippet.clone()),
                    )
                }),
        )
        .child(quick_actions)
        .context_menu(move |mut menu, _window, _cx| {
            let ids_s = ids_ctx.clone();
            let lbl_s = label_ctx.clone();
            let batch_target = ActionTarget::Threads(ids_ctx.clone());
            let open_tid = lead_ctx.clone();
            let le_open = list_open_ctx.clone();
            let le_toggle = list_toggle_ctx.clone();
            let key_toggle = toggle_key_ctx.clone();
            let le_check = list_check_ctx.clone();

            menu = menu
                .item(
                    PopupMenuItem::new("Open latest conversation")
                        .icon(IconName::Mail)
                        .on_click(move |_, window, cx| {
                            if !open_tid.is_empty() {
                                let tid = open_tid.clone();
                                le_open.update(cx, |v, cx| v.open_thread(tid, window, cx));
                            }
                        }),
                )
                .item(
                    PopupMenuItem::new(if expanded_ctx {
                        "Collapse group"
                    } else {
                        "Expand group"
                    })
                    .icon(if expanded_ctx {
                        IconName::ChevronDown
                    } else {
                        IconName::ChevronRight
                    })
                    .on_click(move |_, _, cx| {
                        let key = key_toggle.clone();
                        le_toggle.update(cx, |v, cx| v.toggle_bundle(key, cx));
                    }),
                )
                .separator()
                .item(
                    PopupMenuItem::new(if all_checked {
                        format!("Deselect all ({})", ids_s.len())
                    } else {
                        format!("Select all ({})", ids_s.len())
                    })
                    .icon(IconName::ShieldCheck)
                    .on_click(move |_, _, cx| {
                        le_check.update(cx, |v, cx| v.toggle_check_group(&ids_s, &lbl_s, cx));
                    }),
                )
                .item(action_menu_item(
                    format!("Archive all ({})", ids_ctx.len()),
                    IconName::Archive,
                    &store_ctx,
                    batch_target.clone(),
                    MailAction::Archive,
                ))
                .item(action_menu_item(
                    if mark_read_next {
                        "Mark all read"
                    } else {
                        "Mark all unread"
                    },
                    if mark_read_next {
                        IconName::Eye
                    } else {
                        IconName::EyeOff
                    },
                    &store_ctx,
                    batch_target.clone(),
                    MailAction::SetRead(mark_read_next),
                ))
                .separator();
            for dest in move_targets_ctx.iter() {
                if matches!(dest, FolderKind::Archive | FolderKind::Trash) {
                    continue;
                }
                let dest_label = dest.label();
                menu = menu.item(action_menu_item(
                    format!("Move all to {dest_label}"),
                    icons::folder_icon(dest),
                    &store_ctx,
                    batch_target.clone(),
                    MailAction::MoveTo(dest_label),
                ));
            }
            menu.separator().item(
                action_menu_item(
                    format!("Move all ({}) to Trash", ids_ctx.len()),
                    IconName::Trash,
                    &store_ctx,
                    batch_target,
                    MailAction::Trash,
                )
                .danger(),
            )
        })
}

#[allow(clippy::too_many_arguments)]
fn render_thread_row(
    idx: usize,
    row: &ThreadRow,
    indented: bool,
    show_child_sender: bool,
    selected: bool,
    list_focused: bool,
    checked: bool,
    pinned: bool,
    is_vip: bool,
    any_checked: bool,
    is_screener: bool,
    move_targets: Rc<[FolderKind]>,
    tokens: &S2Tokens,
    metrics: &ListRowMetrics,
    store: Entity<MailStore>,
    list_entity: Entity<ThreadListView>,
) -> impl IntoElement {
    let tid = row.id.clone();
    let tid_click = tid.clone();
    let hover_bg = tokens.hover_bg;
    let group_name: SharedString = format!("thread-row-{idx}").into();
    let sender_display = display_sender(row).to_owned();
    let dmarc_bad = matches!(row.dmarc, DmarcStatus::Fail | DmarcStatus::Suspicious);

    // Compact hover quick-actions overlay the trailing slot without shifting text.
    let quick_actions = {
        let specs: [(&str, IconName, &str, bool, MailAction); 5] = [
            (
                "row-done",
                IconName::Check,
                "Done — mark read & archive (E)",
                false,
                MailAction::Archive,
            ),
            (
                "row-snooze",
                IconName::Clock,
                "Snooze until tomorrow",
                false,
                MailAction::Snooze(SnoozePreset::TomorrowMorning),
            ),
            (
                "row-star",
                if row.starred {
                    IconName::StarFill
                } else {
                    IconName::Star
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
                    IconName::Eye
                } else {
                    IconName::EyeOff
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
                IconName::Trash,
                "Move to Trash (#)",
                false,
                MailAction::Trash,
            ),
        ];

        div()
            .invisible()
            .group_hover(group_name.clone(), |s| s.visible())
            .absolute()
            .right(px(metrics.pad_x))
            .top_0()
            .bottom_0()
            .flex()
            .items_center()
            .child(
                div()
                    .px(px(tokens.gap_bond()))
                    .py(px(2.0))
                    .rounded(px(tokens.radius_md()))
                    .bg(tokens.surface(SurfaceLayer::Elevated))
                    .border_1()
                    .border_color(tokens.border)
                    .shadow(tokens.shadow_elevated())
                    .flex()
                    .flex_row()
                    .items_center()
                    .gap(px(2.0))
                    .children(specs.into_iter().map(|(id, icon, tip, active, action)| {
                        action_btn(
                            (id, idx),
                            ButtonTone::Quiet,
                            icon,
                            None,
                            tip,
                            active,
                            &store,
                            ActionTarget::Thread(tid.clone()),
                            action,
                        )
                    })),
            )
    };

    let screener_pills = is_screener.then(|| {
        row_bond(tokens)
            .flex_shrink_0()
            .child(action_btn(
                ("screener-allow", idx),
                ButtonTone::Secondary,
                IconName::Check,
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
                IconName::Close,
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
    let is_keyboard_focused = selected && list_focused;

    let list_click = list_entity.clone();
    let list_check = list_entity.clone();
    let store_ctx = store;
    let list_ctx = list_entity;
    let tid_check = tid.clone();
    let tid_ctx = tid;
    let sender_email_ctx = row.sender_email.clone();
    let move_targets_ctx = move_targets;
    let starred_ctx = row.starred;
    let unread_ctx = row.unread;
    let pinned_ctx = pinned;
    let vip_ctx = is_vip;

    // Leading unread signal gutter aligned identically with bundle disclosure chevrons.
    let unread_gutter = div()
        .w(px(if indented {
            14.0
        } else {
            metrics.lead_gutter_w
        }))
        .flex_shrink_0()
        .flex()
        .items_center()
        .justify_center()
        .when(row.unread, |el| el.child(status_dot(tokens)));

    // Avatar <-> Checkbox morph slot:
    // - Top-level rows: shown when `metrics.show_avatar || checked || any_checked`.
    // - Indented group children: omit redundant repeated avatar unless checking (`checked || any_checked`).
    let show_avatar_img = !indented && metrics.show_avatar;
    let show_check_slot = show_avatar_img || checked || any_checked;
    let avatar_checkbox_slot = show_check_slot.then(|| {
        let slot_sz = if show_avatar_img {
            metrics.avatar_sz
        } else {
            18.0
        };
        let avatar_group: SharedString = format!("row-avatar-{idx}").into();
        let show_checkbox_always = checked || any_checked || !show_avatar_img;
        div()
            .id(("row-check", idx))
            .group(avatar_group.clone())
            .relative()
            .w(px(slot_sz))
            .h(px(slot_sz))
            .flex_shrink_0()
            .cursor_pointer()
            .on_click(move |ev, _, cx| {
                cx.stop_propagation();
                if ev.modifiers().shift {
                    list_check.update(cx, |v, cx| v.check_visual_range_to(&tid_check, cx));
                } else {
                    list_check.update(cx, |v, cx| v.toggle_check_single(&tid_check, cx));
                }
            })
            .when(show_avatar_img, |el| {
                el.child(
                    div()
                        .w_full()
                        .h_full()
                        .when(show_checkbox_always, |d| d.opacity(0.0))
                        .when(!show_checkbox_always, |d| {
                            d.group_hover(avatar_group.clone(), |s| s.opacity(0.0))
                        })
                        .child(sender_avatar(
                            tokens,
                            &row.sender_name,
                            &row.sender_email,
                            row.avatar_path.as_deref(),
                            slot_sz,
                        )),
                )
            })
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
                    .when(!show_checkbox_always, |d| {
                        d.opacity(0.0)
                            .group_hover(avatar_group.clone(), |s| s.opacity(1.0))
                    })
                    .when(checked, |d| {
                        d.child(icons::icon(IconName::Check, 12.0, tokens.on_accent))
                    }),
            )
    });

    let row_h = if indented {
        metrics.child_row_h
    } else {
        metrics.thread_row_h
    };
    let row_pad_y = if indented {
        (metrics.pad_y - 1.0).max(4.0)
    } else {
        metrics.pad_y
    };
    let primary_fg = if selected {
        tokens.selected_fg
    } else {
        tokens.text_primary
    };

    // Compact indented child row layout vs full top-level row layout.
    let content_col = if indented {
        let child_title = if show_child_sender {
            format!("{sender_display} · {}", row.subject)
        } else {
            row.subject.clone()
        };
        let child_sub = if row.snippet.trim().is_empty() {
            row.sender_email.clone()
        } else {
            row.snippet.trim().to_owned()
        };
        div()
            .flex_1()
            .min_w_0()
            .flex()
            .flex_col()
            .gap(px(metrics.line_gap))
            .child(
                div()
                    .w_full()
                    .h(px(metrics.line1_h))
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
                                    .text_size(px(tokens.text(TYPE_BODY_S)))
                                    .line_height(px(metrics.line1_h))
                                    .font_weight(if row.unread {
                                        WEIGHT_BOLD
                                    } else {
                                        WEIGHT_MEDIUM
                                    })
                                    .text_color(primary_fg)
                                    .child(child_title),
                            )
                            .when(row.starred, |el| {
                                el.child(icons::icon(IconName::StarFill, 11.0, tokens.notice))
                            })
                            .when(row.has_attachments, |el| {
                                el.child(icons::icon(IconName::Paperclip, 11.0, tokens.text_muted))
                            })
                            .when(row.message_count > 1, |el| {
                                el.child(pill_tag(
                                    tokens,
                                    tokens.gray_100,
                                    tokens.text_muted,
                                    row.message_count.to_string(),
                                ))
                            }),
                    )
                    .child(
                        div()
                            .w(px(metrics.timestamp_w))
                            .flex_shrink_0()
                            .text_right()
                            .truncate()
                            .text_size(px(tokens.text(TYPE_DETAIL)))
                            .line_height(px(metrics.line1_h))
                            .text_color(tokens.text_muted)
                            .child(row.timestamp.clone()),
                    ),
            )
            .child(
                div()
                    .w_full()
                    .h(px(metrics.line2_h))
                    .min_w_0()
                    .truncate()
                    .text_size(px(tokens.text(TYPE_DETAIL)))
                    .line_height(px(metrics.line2_h))
                    .text_color(tokens.text_muted)
                    .child(child_sub),
            )
    } else {
        // High-signal secondary micro-badge (at most one, suppressed on narrow widths).
        let micro_badge = (!metrics.compact_width).then(|| {
            if row.needs_reply {
                Some((tokens.notice_soft, tokens.notice, "Follow up"))
            } else if is_vip {
                Some((tokens.notice_soft, tokens.notice, "VIP"))
            } else {
                None
            }
        });

        div()
            .flex_1()
            .min_w_0()
            .flex()
            .flex_col()
            .gap(px(metrics.line_gap))
            // Line 1: Sender + minimal high-signal icons + reserved timestamp column
            .child(
                div()
                    .w_full()
                    .h(px(metrics.line1_h))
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
                                    .line_height(px(metrics.line1_h))
                                    .font_weight(if row.unread {
                                        WEIGHT_BOLD
                                    } else {
                                        WEIGHT_MEDIUM
                                    })
                                    .text_color(primary_fg)
                                    .child(sender_display),
                            )
                            .when(row.message_count > 1, |el| {
                                el.child(pill_tag(
                                    tokens,
                                    tokens.gray_100,
                                    tokens.text_muted,
                                    row.message_count.to_string(),
                                ))
                            })
                            .when(dmarc_bad, |el| {
                                el.child(icons::icon(
                                    IconName::ShieldAlert,
                                    12.0,
                                    if row.dmarc == DmarcStatus::Suspicious {
                                        tokens.negative
                                    } else {
                                        tokens.notice
                                    },
                                ))
                            })
                            .when(pinned, |el| {
                                el.child(icons::icon(IconName::Sparkles, 11.0, tokens.accent))
                            })
                            .when(row.starred, |el| {
                                el.child(icons::icon(IconName::StarFill, 12.0, tokens.notice))
                            })
                            .when(row.has_attachments, |el| {
                                el.child(icons::icon(IconName::Paperclip, 12.0, tokens.text_muted))
                            })
                            .when_some(micro_badge.flatten(), |el, (bg, fg, lbl)| {
                                el.child(pill_tag(tokens, bg, fg, lbl))
                            }),
                    )
                    .child(
                        div()
                            .w(px(metrics.timestamp_w))
                            .flex_shrink_0()
                            .text_right()
                            .truncate()
                            .text_size(px(tokens.text(TYPE_DETAIL)))
                            .line_height(px(metrics.line1_h))
                            .font_weight(if row.unread {
                                WEIGHT_MEDIUM
                            } else {
                                WEIGHT_REGULAR
                            })
                            .text_color(if row.unread {
                                tokens.text_secondary
                            } else {
                                tokens.text_muted
                            })
                            .child(row.timestamp.clone()),
                    ),
            )
            // Line 2: Protected full-width subject (optional screener pills on right)
            .child(
                div()
                    .w_full()
                    .h(px(metrics.line2_h))
                    .flex()
                    .flex_row()
                    .items_center()
                    .justify_between()
                    .gap(px(tokens.gap_peer()))
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .truncate()
                            .text_size(px(tokens.text(TYPE_BODY_S)))
                            .line_height(px(metrics.line2_h))
                            .font_weight(if row.unread {
                                WEIGHT_MEDIUM
                            } else {
                                WEIGHT_REGULAR
                            })
                            .text_color(primary_fg)
                            .child(row.subject.clone()),
                    )
                    .when_some(screener_pills, |el, pills| el.child(pills)),
            )
            // Line 3: Optional preview snippet (omitted at compact density or narrow width)
            .when(metrics.show_snippet_line, |el| {
                el.child(
                    div()
                        .w_full()
                        .h(px(metrics.line3_h))
                        .min_w_0()
                        .truncate()
                        .text_size(px(tokens.text(TYPE_DETAIL)))
                        .line_height(px(metrics.line3_h))
                        .text_color(tokens.text_muted)
                        .child(row.snippet.trim().to_owned()),
                )
            })
    };

    div()
        .id(("thread-row", idx))
        .group(group_name)
        .relative()
        .w_full()
        .h(px(row_h))
        .pl(px(if indented {
            metrics.pad_x + metrics.lead_gutter_w
        } else {
            (metrics.pad_x - 4.0).max(2.0)
        }))
        .pr(px(metrics.pad_x))
        .py(px(row_pad_y))
        .bg(row_bg)
        .border_b_1()
        .border_color(tokens.border)
        .when(indented, |el| {
            el.border_l_2().border_color(if selected {
                tokens.accent
            } else {
                tokens.border_strong
            })
        })
        .when(is_keyboard_focused, |el| {
            el.border_2().border_color(tokens.accent)
        })
        .flex()
        .flex_row()
        .items_center()
        .gap(px(tokens.gap_peer()))
        .cursor_pointer()
        .when(!selected && !checked, |el| {
            el.hover(move |s| s.bg(hover_bg))
        })
        .on_click(move |ev, window, cx| {
            if ev.modifiers().shift {
                list_click.update(cx, |v, cx| v.check_visual_range_to(&tid_click, cx));
                return;
            }
            if ev.modifiers().control || ev.modifiers().platform {
                list_click.update(cx, |v, cx| v.toggle_check_single(&tid_click, cx));
                return;
            }
            let tid = tid_click.clone();
            list_click.update(cx, |v, cx| v.open_thread(tid, window, cx));
        })
        .child(unread_gutter)
        .when_some(avatar_checkbox_slot, |el, slot| el.child(slot))
        .child(content_col)
        .when(!is_screener, |el| el.child(quick_actions))
        .context_menu(move |mut menu, _window, _cx| {
            let target = ActionTarget::Thread(tid_ctx.clone());

            let sender_ops: [(&str, IconName, fn(&mut MailStore, &str)); 4] = [
                ("Select all from this sender", IconName::Check, |s, e| {
                    s.select_by_sender(e);
                }),
                (
                    "Sweep: Archive all from sender",
                    IconName::Archive,
                    |s, e| {
                        s.sweep_sender(e, false, false);
                    },
                ),
                (
                    "Sweep: Keep latest & archive older",
                    IconName::Archive,
                    |s, e| {
                        s.sweep_sender(e, true, false);
                    },
                ),
                ("Sweep: Trash all from sender", IconName::Trash, |s, e| {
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
                ("Reply", IconName::Reply, false, false),
                ("Reply All", IconName::Reply, true, false),
                ("Forward", IconName::Forward, false, true),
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
                    IconName::Check,
                    MailAction::Archive,
                ),
                (
                    if starred_ctx {
                        "Unstar (S)"
                    } else {
                        "Star (S)"
                    },
                    if starred_ctx {
                        IconName::StarOff
                    } else {
                        IconName::Star
                    },
                    MailAction::ToggleStar,
                ),
                (
                    if pinned_ctx {
                        "Unpin Thread (P)"
                    } else {
                        "Pin to Top (P)"
                    },
                    IconName::Sparkles,
                    MailAction::TogglePin,
                ),
                (
                    if vip_ctx {
                        "Remove VIP Sender"
                    } else {
                        "Mark Sender as VIP"
                    },
                    IconName::Star,
                    MailAction::ToggleVip,
                ),
                (
                    if unread_ctx {
                        "Mark as Read (U)"
                    } else {
                        "Mark as Unread (U)"
                    },
                    if unread_ctx {
                        IconName::Eye
                    } else {
                        IconName::EyeOff
                    },
                    MailAction::ToggleRead,
                ),
                (
                    "Snooze Tomorrow",
                    IconName::Clock,
                    MailAction::Snooze(SnoozePreset::TomorrowMorning),
                ),
                ("Unsubscribe", IconName::Bell, MailAction::Unsubscribe),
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
                    icons::folder_icon(dest),
                    &store_ctx,
                    target.clone(),
                    MailAction::MoveTo(dest_label),
                ));
            }

            menu.separator().item(
                action_menu_item(
                    "Move to Trash (#)",
                    IconName::Trash,
                    &store_ctx,
                    target,
                    MailAction::Trash,
                )
                .danger(),
            )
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
        let store_sort = store.sort_mode();
        let store_group = store.group_mode();
        let active_range = store.time_range().clone();
        let checked_count = store.checked_count();
        let move_targets = (checked_count > 0).then(|| store.available_move_targets());
        let split_counts = show_splits.then(|| SplitKind::ALL.map(|s| (s, store.split_count(s))));
        let list_ver = store.list_version();
        let threads_snapshot = store.visible_threads();
        let thread_count = threads_snapshot.len();
        let search_query = store.search_query().to_owned();
        let is_syncing = store.is_syncing();
        let status_line = if search_query.trim().is_empty() {
            store.status_line().to_owned()
        } else {
            format!("Loaded mail only · {}", store.status_line())
        };

        // Sync view-layer grouping/ordering if changed externally (e.g. Command Palette).
        if (store_group, store_sort) != self.last_store_modes {
            let (next_grouping, next_order) =
                infer_grouping_order(store_group, store_sort, self.list_order);
            self.list_grouping = next_grouping;
            self.list_order = next_order;
            self.last_store_modes = (store_group, store_sort);
            self.frozen_order = None;
        }

        // Freeze reordering while multi-selecting; release once selection clears.
        if checked_count == 0 {
            if self.frozen_order.is_some() {
                self.frozen_order = None;
                self.bundle_expand_version = self.bundle_expand_version.wrapping_add(1);
            }
            self.last_check_anchor = None;
        } else if self.frozen_order.is_none() && !self.top_level_order.is_empty() {
            self.frozen_order = Some(self.top_level_order.clone());
        }

        // Compute adaptive row metrics from actual rendered list pane width.
        let measured_w = f32::from(self.scroll_handle.base_handle().bounds().size.width);
        let pane_width = if measured_w > 1.0 {
            measured_w
        } else if prefs.layout == LayoutMode::Right {
            DEFAULT_SPLIT_LIST_WIDTH_PX
        } else {
            f32::from(window.viewport_size().width)
        };
        let metrics = ListRowMetrics::compute(&tokens, pane_width);
        let effective_order = self.list_order.effective(self.list_grouping);

        if self.cached_version != list_ver
            || self.cached_metrics != Some(metrics)
            || self.cached_bundle_expand_version != self.bundle_expand_version
            || self.cached_grouping != self.list_grouping
            || self.cached_order != effective_order
        {
            let built = build_list_entries(
                threads_snapshot,
                self.list_grouping,
                effective_order,
                &self.expanded_bundles,
                self.frozen_order.as_deref(),
                &metrics,
            );
            store.remember_visual_order(
                visual_nav_items(&built.entries)
                    .into_iter()
                    .map(|(_, index)| index),
            );
            self.entries = built.entries;
            self.item_sizes = built.item_sizes;
            self.thread_to_entry = built.thread_to_entry;
            self.bundle_count = built.bundle_count;
            self.top_level_order = built.top_level_order;
            self.cached_version = list_ver;
            self.cached_metrics = Some(metrics);
            self.cached_bundle_expand_version = self.bundle_expand_version;
            self.cached_grouping = self.list_grouping;
            self.cached_order = effective_order;
        }
        let item_sizes = self.item_sizes.clone();
        let _ = store;

        let store_handle = self.store.clone();
        let list_entity = cx.entity();
        let has_query = !search_query.trim().is_empty();
        let range_label = active_range.label();
        let range_active = active_range.is_active();
        let scope_parts = build_active_scope_parts(
            active_filter,
            &active_range,
            show_splits,
            active_split,
            &search_query,
        );
        let filter_scope_active = active_filter != FilterMode::All
            || range_active
            || (show_splits && active_split != SplitKind::All);
        let screener_pending = split_counts
            .as_ref()
            .and_then(|counts| {
                counts
                    .iter()
                    .find(|(s, _)| *s == SplitKind::Screener)
                    .map(|(_, c)| *c)
            })
            .unwrap_or(0);

        // Unified Filter menu: consolidates status filter, time range, and Inbox category.
        let filter_btn = {
            let sh_filter = store_handle.clone();
            let le_filter = list_entity.clone();
            let range_menu = active_range.clone();
            let split_menu = split_counts;
            let active_tip = if scope_parts.is_empty() {
                "Filter by status, date, or category".to_owned()
            } else {
                format!("Filters active: {}", scope_parts.join(" · "))
            };
            kit_btn(
                "list-filters-menu",
                ButtonTone::Quiet,
                Some(IconName::ListFilter),
                None,
                Some(&active_tip),
            )
            .xsmall()
            .selected(filter_scope_active || self.show_custom_range)
            .dropdown_menu(move |mut menu, _window, _cx| {
                menu = menu.label("Show");
                for mode in FilterMode::ALL {
                    let sh = sh_filter.clone();
                    menu = menu.item(
                        PopupMenuItem::new(filter_menu_label(&mode))
                            .checked(active_filter == mode)
                            .on_click(move |_, _, cx| {
                                sh.update(cx, |s, cx| {
                                    s.set_filter_mode(mode);
                                    cx.notify();
                                });
                            }),
                    );
                }

                menu = menu.separator().label("Date");
                for preset in TimeRange::PRESETS {
                    let sh = sh_filter.clone();
                    let le = le_filter.clone();
                    menu = menu.item(
                        PopupMenuItem::new(preset.label())
                            .checked(preset.matches_range(&range_menu))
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
                let le_custom = le_filter.clone();
                let is_custom = matches!(range_menu, TimeRange::Custom { .. });
                menu = menu.item(
                    PopupMenuItem::new("Custom date range…")
                        .checked(is_custom)
                        .on_click(move |_, _, cx| {
                            le_custom.update(cx, |v, cx| {
                                v.show_custom_range = !v.show_custom_range;
                                v.custom_range_error = None;
                                cx.notify();
                            });
                        }),
                );

                if let Some(counts) = split_menu {
                    menu = menu.separator().label("Inbox category");
                    for (split, split_count) in counts {
                        let sh = sh_filter.clone();
                        let lbl = if split == SplitKind::Screener && split_count > 0 {
                            format!("{} ({split_count})", split.label())
                        } else {
                            split.label().to_owned()
                        };
                        menu = menu.item(
                            PopupMenuItem::new(lbl)
                                .checked(active_split == split)
                                .on_click(move |_, _, cx| {
                                    sh.update(cx, |s, cx| {
                                        s.set_split(split);
                                        cx.notify();
                                    });
                                }),
                        );
                    }
                }

                if filter_scope_active {
                    let le_clear = le_filter.clone();
                    menu = menu.separator().item(
                        PopupMenuItem::new("Clear all filters")
                            .icon(IconName::Close)
                            .on_click(move |_, window, cx| {
                                le_clear.update(cx, |v, cx| v.clear_all_filters(window, cx));
                            }),
                    );
                }
                menu
            })
        };

        // Row 1: Compact folder header + unified Filter & Sync controls
        let header_row = div()
            .w_full()
            .h(px((34.0 * tokens.scale()).round()))
            .px(px(metrics.pad_x))
            .flex()
            .flex_row()
            .items_center()
            .justify_between()
            .gap(px(tokens.gap_peer()))
            .child(
                row_bond(&tokens)
                    .min_w_0()
                    .flex_1()
                    .child(
                        div()
                            .min_w_0()
                            .truncate()
                            .text_size(px(tokens.text(TYPE_TITLE_S)))
                            .font_weight(WEIGHT_BOLD)
                            .text_color(tokens.text_primary)
                            .child(folder_label.clone()),
                    )
                    .when(thread_count > 0, |el| {
                        el.child(
                            div()
                                .flex_shrink_0()
                                .text_size(px(tokens.text(TYPE_DETAIL)))
                                .text_color(tokens.text_muted)
                                .child(thread_count.to_string()),
                        )
                    }),
            )
            .child(
                row_bond(&tokens)
                    .flex_shrink_0()
                    .when(
                        show_splits
                            && active_split != SplitKind::Screener
                            && screener_pending > 0
                            && !metrics.compact_width,
                        |el| {
                            let sh = store_handle.clone();
                            let lbl = if screener_pending > 99 {
                                "Screener 99+".to_owned()
                            } else {
                                format!("Screener {screener_pending}")
                            };
                            el.child(
                                kit_btn(
                                    "list-screener-shortcut",
                                    ButtonTone::Quiet,
                                    None,
                                    Some(&lbl),
                                    Some("Review first-time senders in Screener"),
                                )
                                .xsmall()
                                .on_click(move |_, _, cx| {
                                    sh.update(cx, |s, cx| {
                                        s.set_split(SplitKind::Screener);
                                        cx.notify();
                                    });
                                }),
                            )
                        },
                    )
                    .child(filter_btn)
                    .child({
                        let le = list_entity.clone();
                        kit_btn(
                            "list-sync-now",
                            ButtonTone::Quiet,
                            Some(IconName::RefreshCw),
                            if is_syncing && !metrics.compact_width {
                                Some("Syncing")
                            } else {
                                None
                            },
                            Some("Refresh active folder & Inbox now (Ctrl+R)"),
                        )
                        .xsmall()
                        .selected(is_syncing)
                        .on_click(move |_, _, cx| {
                            le.update(cx, |_, cx| cx.emit(ThreadListEvent::RequestSync));
                        })
                    }),
            );

        // Row 2: Compact search input
        let search_focused = self.search_input.focus_handle(cx).is_focused(window);
        let search_row = div()
            .w_full()
            .px(px(metrics.pad_x))
            .pb(px(tokens.gap_bond()))
            .child(
                div()
                    .w_full()
                    .h(px((28.0 * tokens.scale()).round()))
                    .px(px(tokens.gap_peer()))
                    .rounded(px(tokens.radius_md()))
                    .border_1()
                    .border_color(if search_focused {
                        tokens.accent
                    } else {
                        tokens.border
                    })
                    .bg(tokens.surface(SurfaceLayer::Layer1))
                    .flex()
                    .flex_row()
                    .items_center()
                    .gap(px(tokens.gap_bond()))
                    .child(icons::icon(IconName::Search, 13.0, tokens.text_muted))
                    .child(
                        div().flex_1().min_w_0().child(
                            Input::new(&self.search_input)
                                .appearance(false)
                                .bordered(false)
                                .cleanable(true),
                        ),
                    )
                    .when(!has_query && !search_focused, |el| {
                        el.child(kbd_hint(&tokens, "/"))
                    }),
            );

        // Row 3: One short non-wrapping row for Group by (None / Sender / Type) and Order (Latest / Oldest / Count)
        let active_grouping = self.list_grouping;
        let group_dropdown = {
            let le = list_entity.clone();
            kit_btn(
                "list-group-by",
                ButtonTone::Quiet,
                Some(IconName::Folder),
                Some(active_grouping.short_label()),
                Some("Group conversations by None, Sender, or Type"),
            )
            .xsmall()
            .selected(active_grouping.is_grouped())
            .dropdown_caret(true)
            .dropdown_menu(move |mut menu, _window, _cx| {
                for mode in ListGrouping::ALL {
                    let le = le.clone();
                    menu = menu.item(
                        PopupMenuItem::new(mode.label())
                            .checked(active_grouping == mode)
                            .on_click(move |_, _, cx| {
                                le.update(cx, |v, cx| v.set_grouping(mode, cx));
                            }),
                    );
                }
                menu
            })
        };

        let order_dropdown = {
            let le = list_entity.clone();
            let grouped = active_grouping.is_grouped();
            kit_btn(
                "list-order-by",
                ButtonTone::Quiet,
                Some(IconName::ChevronsUpDown),
                Some(effective_order.short_label()),
                Some("Order by Latest activity, Oldest activity, or Count (groups only)"),
            )
            .xsmall()
            .selected(effective_order != ListOrder::Latest)
            .dropdown_caret(true)
            .dropdown_menu(move |mut menu, _window, _cx| {
                for ord in ListOrder::ALL {
                    let le = le.clone();
                    let disabled = ord == ListOrder::Count && !grouped;
                    menu = menu.item(
                        PopupMenuItem::new(ord.label())
                            .checked(effective_order == ord)
                            .disabled(disabled)
                            .on_click(move |_, _, cx| {
                                if !disabled {
                                    le.update(cx, |v, cx| v.set_order(ord, cx));
                                }
                            }),
                    );
                }
                menu
            })
        };

        let group_order_row = div()
            .w_full()
            .h(px((28.0 * tokens.scale()).round()))
            .px(px(metrics.pad_x))
            .pb(px(tokens.gap_bond()))
            .flex()
            .flex_row()
            .items_center()
            .justify_between()
            .gap(px(tokens.gap_bond()))
            .child(group_dropdown)
            .child(order_dropdown);

        // Conditional clearable summary strip when any filter/date/category scope is active
        let active_filter_strip = filter_scope_active.then(|| {
            let le_clear = list_entity.clone();
            let summary = scope_parts.join(" · ");
            div()
                .w_full()
                .px(px(metrics.pad_x))
                .py(px(tokens.gap_bond()))
                .bg(tokens.surface(SurfaceLayer::Layer1))
                .flex()
                .flex_row()
                .items_center()
                .justify_between()
                .gap(px(tokens.gap_bond()))
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .truncate()
                        .text_size(px(tokens.text(TYPE_DETAIL)))
                        .font_weight(WEIGHT_MEDIUM)
                        .text_color(tokens.text_secondary)
                        .child(summary),
                )
                .child(
                    kit_btn(
                        "list-clear-filters",
                        ButtonTone::Quiet,
                        Some(IconName::Close),
                        Some("Clear"),
                        Some("Clear active filters"),
                    )
                    .xsmall()
                    .on_click(move |_, window, cx| {
                        le_clear.update(cx, |v, cx| v.clear_all_filters(window, cx));
                    }),
                )
        });

        let custom_range_bar = self.show_custom_range.then(|| {
            let le_apply = list_entity.clone();
            let le_clear = list_entity.clone();
            let sh_clear = store_handle.clone();
            div()
                .w_full()
                .px(px(metrics.pad_x))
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
                                .min_w(px(100.0))
                                .px(px(6.0))
                                .py(px(2.0))
                                .rounded(px(tokens.radius_md()))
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
                                .min_w(px(100.0))
                                .px(px(6.0))
                                .py(px(2.0))
                                .rounded(px(tokens.radius_md()))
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
                                Some(IconName::Check),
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
                                Some(IconName::Close),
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

        // Bulk selection action bar: explicitly confirms "{N} conversations selected"
        let bulk_bar = move_targets.map(|targets| {
            let sh_all = store_handle.clone();
            let sh_move = store_handle.clone();
            let sh_clear = store_handle.clone();
            let all_selected = thread_count > 0 && checked_count >= thread_count;

            let bulk_actions: [(&str, IconName, &str, MailAction); 5] = [
                (
                    "bulk-done",
                    IconName::Check,
                    "Done — mark read & archive selected (E)",
                    MailAction::Archive,
                ),
                (
                    "bulk-mark-read",
                    IconName::Eye,
                    "Mark selected read",
                    MailAction::SetRead(true),
                ),
                (
                    "bulk-mark-unread",
                    IconName::EyeOff,
                    "Mark selected unread",
                    MailAction::SetRead(false),
                ),
                (
                    "bulk-star",
                    IconName::Star,
                    "Star selected",
                    MailAction::SetStar(true),
                ),
                (
                    "bulk-trash",
                    IconName::Trash,
                    "Trash selected",
                    MailAction::Trash,
                ),
            ];

            div()
                .w_full()
                .px(px(metrics.pad_x))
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
                                Some(IconName::Check),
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
                                .child(format_selected_conversations(checked_count)),
                        ),
                )
                .child(
                    div()
                        .flex()
                        .flex_row()
                        .flex_wrap()
                        .items_center()
                        .gap(px(tokens.gap_bond()))
                        .child(
                            kit_btn(
                                "bulk-relabel-menu",
                                ButtonTone::Secondary,
                                Some(IconName::Folder),
                                Some("Move"),
                                Some("Move or relabel all selected conversations"),
                            )
                            .xsmall()
                            .dropdown_caret(true)
                            .dropdown_menu(
                                move |mut menu, _window, _cx| {
                                    for dest in &targets {
                                        let dest_label = dest.label();
                                        menu = menu.item(action_menu_item(
                                            format!("Move to {dest_label}"),
                                            icons::folder_icon(dest),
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
                                Some(IconName::Close),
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

        // Virtualized thread list or scope-preserving empty state
        let body: AnyElement = if thread_count == 0 {
            let has_scope = !scope_parts.is_empty();
            let (title, subtitle) = if has_scope {
                (
                    "No matching conversations".to_owned(),
                    format!("Scope: {folder_label} · {}", scope_parts.join(" · ")),
                )
            } else {
                (
                    format!("{folder_label} is clear"),
                    "You're all caught up here.".to_owned(),
                )
            };
            let le_clear = list_entity.clone();
            div()
                .size_full()
                .flex()
                .flex_col()
                .items_center()
                .justify_center()
                .gap(px(tokens.gap_peer()))
                .child(div().flex_shrink_0().child(empty_state(
                    &tokens,
                    IconName::Inbox,
                    &title,
                    &subtitle,
                )))
                .when(has_scope, |el| {
                    el.child(
                        kit_btn(
                            "empty-clear-scope",
                            ButtonTone::Secondary,
                            Some(IconName::Close),
                            Some("Clear filters"),
                            Some("Reset search and active filters"),
                        )
                        .xsmall()
                        .on_click(move |_, window, cx| {
                            le_clear.update(cx, |v, cx| v.clear_all_filters(window, cx));
                        }),
                    )
                })
                .into_any_element()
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

        let footer_summary = match (
            self.list_grouping.is_grouped() && self.bundle_count > 0,
            range_active,
        ) {
            (true, true) => format!(
                "{thread_count} · {} groups · {range_label}",
                self.bundle_count
            ),
            (true, false) => format!("{thread_count} · {} groups", self.bundle_count),
            (false, true) => format!("{thread_count} · {range_label}"),
            (false, false) => format!("{thread_count} conversations"),
        };

        surface(&tokens, SurfaceLayer::Layer2)
            .id("thread-list-pane")
            .size_full()
            .track_focus(&self.focus_handle)
            .on_key_down(cx.listener(Self::on_key_down))
            .flex()
            .flex_col()
            .child(header_row)
            .child(search_row)
            .child(group_order_row)
            .when_some(active_filter_strip, |el, strip| {
                el.child(hairline_h(&tokens)).child(strip)
            })
            .when_some(custom_range_bar, |el, bar| {
                el.child(hairline_h(&tokens)).child(bar)
            })
            .when_some(bulk_bar, |el, bar| el.child(hairline_h(&tokens)).child(bar))
            .child(hairline_h(&tokens))
            .child(div().flex_1().min_h_0().w_full().child(body))
            .when(!status_line.is_empty(), |el| {
                el.child(hairline_h(&tokens)).child(
                    div()
                        .w_full()
                        .h(px(26.0))
                        .px(px(metrics.pad_x))
                        .flex()
                        .items_center()
                        .justify_between()
                        .gap(px(tokens.gap_group()))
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
    use crate::store::{ThemePreset, UiScale};
    use crate::ui::tokens::ThemeMode;

    fn test_metrics(density: Density, scale: UiScale, pane_width: f32) -> ListRowMetrics {
        let tokens = S2Tokens::for_preset(ThemeMode::Light, ThemePreset::Spectrum, density, scale);
        ListRowMetrics::compute(&tokens, pane_width)
    }

    fn default_metrics() -> ListRowMetrics {
        test_metrics(Density::Comfortable, UiScale::Default, 360.0)
    }

    fn sample_row(
        id: &str,
        sender: &str,
        email: &str,
        subject: &str,
        ts: i64,
        unread: bool,
    ) -> Arc<ThreadRow> {
        sample_row_in_group(id, sender, email, subject, ts, unread, "Today")
    }

    fn sample_row_in_group(
        id: &str,
        sender: &str,
        email: &str,
        subject: &str,
        ts: i64,
        unread: bool,
        date_group: &str,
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
            date_group: date_group.into(),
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

        let metrics = default_metrics();
        let expanded = HashSet::new();
        let built = build_list_entries(
            &threads,
            ListGrouping::Type,
            ListOrder::Count,
            &expanded,
            None,
            &metrics,
        );
        assert_eq!(built.bundle_count, 3);
        assert_eq!(built.entries.len(), built.item_sizes.len());
        let bundle_counts: Vec<(String, usize, usize)> = built
            .entries
            .iter()
            .filter_map(|e| match e {
                ListEntry::Bundle(b) => Some((b.subtitle.clone(), b.total_count, b.unread_count)),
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
        let thread_rows = built
            .entries
            .iter()
            .filter(|e| matches!(e, ListEntry::Thread { .. }))
            .count();
        assert_eq!(thread_rows, 1);

        let polar_free_key = normalized_type_key(&threads[0]);
        let mut expanded = HashSet::new();
        expanded.insert(polar_free_key);
        let built_exp = build_list_entries(
            &threads,
            ListGrouping::Type,
            ListOrder::Count,
            &expanded,
            None,
            &metrics,
        );
        let indented_rows = built_exp
            .entries
            .iter()
            .filter(|e| matches!(e, ListEntry::Thread { indented: true, .. }))
            .count();
        assert_eq!(indented_rows, 3);
    }

    #[test]
    fn latest_and_oldest_order_interleave_groups_and_singletons_with_explicit_pins() {
        let threads = vec![
            sample_row_in_group(
                "pin",
                "VIP",
                "vip@example.com",
                "Urgent",
                500,
                true,
                "Pinned",
            ),
            sample_row(
                "g1-old",
                "Northwind",
                "billing@nw.io",
                "Nov invoice",
                1000,
                false,
            ),
            sample_row(
                "g1-new",
                "Northwind",
                "billing@nw.io",
                "Dec invoice",
                2000,
                true,
            ),
            sample_row("solo-mid", "Lena", "lena@studio.io", "Seats", 1500, true),
            sample_row("g2-a", "Polar", "sales@polar.sh", "Sale 1", 1200, true),
            sample_row("g2-b", "Polar", "sales@polar.sh", "Sale 2", 1100, false),
        ];
        let metrics = default_metrics();

        // Latest: Pinned first, then Northwind (max 2000), Lena singleton (1500), Polar (max 1200)
        let latest = build_list_entries(
            &threads,
            ListGrouping::Sender,
            ListOrder::Latest,
            &HashSet::new(),
            None,
            &metrics,
        );
        let latest_leads: Vec<&str> = visual_nav_items(&latest.entries)
            .into_iter()
            .map(|(_, idx)| threads[idx].id.as_str())
            .collect();
        assert_eq!(latest_leads, vec!["pin", "g1-new", "solo-mid", "g2-a"]);

        // Oldest: Pinned still explicit at top, then Polar (1200), Lena (1500), Northwind (2000)
        // Group lead remains the newest eligible conversation (`g2-a`, `g1-new`).
        let oldest = build_list_entries(
            &threads,
            ListGrouping::Sender,
            ListOrder::Oldest,
            &HashSet::new(),
            None,
            &metrics,
        );
        let oldest_leads: Vec<&str> = visual_nav_items(&oldest.entries)
            .into_iter()
            .map(|(_, idx)| threads[idx].id.as_str())
            .collect();
        assert_eq!(oldest_leads, vec!["pin", "g2-a", "solo-mid", "g1-new"]);
    }

    #[test]
    fn count_order_only_applies_to_groups_and_flat_oldest_reverses_chronologically() {
        assert_eq!(
            ListOrder::Count.effective(ListGrouping::None),
            ListOrder::Latest
        );
        assert_eq!(
            ListOrder::Count.effective(ListGrouping::Sender),
            ListOrder::Count
        );
        assert_eq!(
            ListOrder::Count.effective(ListGrouping::Type),
            ListOrder::Count
        );

        let threads = vec![
            sample_row_in_group("t3", "A", "a@x.com", "Newest", 300, true, "Today"),
            sample_row_in_group("t2", "B", "b@x.com", "Middle", 200, false, "Yesterday"),
            sample_row_in_group("t1", "C", "c@x.com", "Oldest", 100, false, "Earlier"),
        ];
        let metrics = default_metrics();
        let flat_oldest = build_list_entries(
            &threads,
            ListGrouping::None,
            ListOrder::Oldest,
            &HashSet::new(),
            None,
            &metrics,
        );
        let nav: Vec<&str> = visual_nav_items(&flat_oldest.entries)
            .into_iter()
            .map(|(_, idx)| threads[idx].id.as_str())
            .collect();
        assert_eq!(nav, vec!["t1", "t2", "t3"]);
    }

    #[test]
    fn frozen_order_prevents_reordering_while_selecting() {
        let initial_threads = vec![
            sample_row("a1", "Alpha", "a@x.com", "A1", 2000, true),
            sample_row("a2", "Alpha", "a@x.com", "A2", 1800, false),
            sample_row("b1", "Beta", "b@x.com", "B1", 1500, true),
            sample_row("b2", "Beta", "b@x.com", "B2", 1400, false),
        ];
        let metrics = default_metrics();
        let initial = build_list_entries(
            &initial_threads,
            ListGrouping::Sender,
            ListOrder::Latest,
            &HashSet::new(),
            None,
            &metrics,
        );
        let frozen = initial.top_level_order.clone();

        // Now Beta receives a newer message (ts 3000) while user is mid-selection.
        let updated_threads = vec![
            sample_row("b3", "Beta", "b@x.com", "B3 new", 3000, true),
            sample_row("a1", "Alpha", "a@x.com", "A1", 2000, true),
            sample_row("a2", "Alpha", "a@x.com", "A2", 1800, false),
            sample_row("b1", "Beta", "b@x.com", "B1", 1500, true),
            sample_row("b2", "Beta", "b@x.com", "B2", 1400, false),
        ];
        let kept = build_list_entries(
            &updated_threads,
            ListGrouping::Sender,
            ListOrder::Latest,
            &HashSet::new(),
            Some(&frozen),
            &metrics,
        );
        let kept_titles: Vec<&str> = kept
            .entries
            .iter()
            .filter_map(|e| match e {
                ListEntry::Bundle(b) => Some(b.title.as_str()),
                _ => None,
            })
            .collect();
        assert_eq!(kept_titles, vec!["Alpha", "Beta"]);
    }

    #[test]
    fn group_ids_are_separate_from_thread_ids_and_reader_stepping_works_while_collapsed() {
        let threads = vec![
            sample_row("m1", "Matari", "support@matari.com", "Ticket 1", 3000, true),
            sample_row("m2", "Matari", "support@matari.com", "Ticket 2", 2000, true),
            sample_row(
                "m3",
                "Matari",
                "support@matari.com",
                "Ticket 3",
                1000,
                false,
            ),
        ];
        let metrics = default_metrics();
        let built = build_list_entries(
            &threads,
            ListGrouping::Sender,
            ListOrder::Latest,
            &HashSet::new(),
            None,
            &metrics,
        );
        let (_, bundle) = bundle_for_thread(&built.entries, &threads, "m1").expect("bundle");
        assert!(!bundle.expanded);
        assert_ne!(bundle.key, "m1");
        assert!(bundle.key.starts_with("sender::"));

        for id in ["m1", "m2", "m3"] {
            for delta in [-1, 1] {
                assert_eq!(
                    adjacent_member(&threads, ListGrouping::Sender, id, delta),
                    step_group_member(&built.entries, &threads, id, delta)
                );
            }
        }
        // Stepping forward/backward browses other members without expanding the list.
        assert_eq!(
            step_group_member(&built.entries, &threads, "m1", 1).as_deref(),
            Some("m2")
        );
        assert_eq!(
            step_group_member(&built.entries, &threads, "m2", 1).as_deref(),
            Some("m3")
        );
        assert_eq!(step_group_member(&built.entries, &threads, "m3", 1), None);
        assert_eq!(
            step_group_member(&built.entries, &threads, "m2", -1).as_deref(),
            Some("m1")
        );
    }

    #[test]
    fn visual_range_selection_and_tristate_check_cover_collapsed_and_expanded_groups() {
        assert_eq!(CheckState::from_counts(0, 3), CheckState::Unchecked);
        assert_eq!(CheckState::from_counts(1, 3), CheckState::Partial);
        assert_eq!(CheckState::from_counts(3, 3), CheckState::AllChecked);

        let threads = vec![
            sample_row("solo1", "Lena", "lena@x.com", "Top", 4000, true),
            sample_row("g1", "Polar", "p@polar.sh", "Sale 1", 3000, true),
            sample_row("g2", "Polar", "p@polar.sh", "Sale 2", 2500, false),
            sample_row("solo2", "Theo", "theo@x.com", "Bottom", 1000, false),
        ];
        let metrics = default_metrics();

        // Collapsed: range from solo1 to solo2 includes all conversations in the spanned bundle.
        let collapsed = build_list_entries(
            &threads,
            ListGrouping::Sender,
            ListOrder::Latest,
            &HashSet::new(),
            None,
            &metrics,
        );
        assert_eq!(
            visual_range_thread_ids(&collapsed.entries, &threads, "solo1", "solo2"),
            vec!["solo1", "g1", "g2", "solo2"]
        );

        // Expanded: range from g2 to solo2 selects only g2 and solo2 (not g1).
        let mut expanded_set = HashSet::new();
        expanded_set.insert(normalized_sender_key(&threads[1]));
        let expanded = build_list_entries(
            &threads,
            ListGrouping::Sender,
            ListOrder::Latest,
            &expanded_set,
            None,
            &metrics,
        );
        assert_eq!(
            visual_range_thread_ids(&expanded.entries, &threads, "g2", "solo2"),
            vec!["g2", "solo2"]
        );
    }

    #[test]
    fn adaptive_row_metrics_and_virtual_item_sizes_agree_across_densities_scales_and_widths() {
        let threads = vec![
            sample_row("g1", "Polar", "p@polar.sh", "Sale 1", 3000, true),
            sample_row("g2", "Polar", "p@polar.sh", "Sale 2", 2000, false),
            sample_row("solo", "Lena", "lena@x.com", "Hello", 1000, true),
        ];
        let mut expanded = HashSet::new();
        expanded.insert(normalized_sender_key(&threads[0]));

        for scale in UiScale::ALL {
            let narrow_m = test_metrics(Density::Comfortable, scale, 260.0);
            assert!(narrow_m.compact_width);
            assert!(!narrow_m.show_avatar);
            assert!(!narrow_m.show_snippet_line);

            let compact_m = test_metrics(Density::Compact, scale, 360.0);
            assert!(!compact_m.compact_width);
            assert!(compact_m.show_avatar);
            assert!(!compact_m.show_snippet_line);

            let regular_m = test_metrics(Density::Comfortable, scale, 360.0);
            assert!(regular_m.show_avatar);
            assert!(regular_m.show_snippet_line);
            assert!(regular_m.thread_row_h > compact_m.thread_row_h);

            let spacious_m = test_metrics(Density::Spacious, scale, 360.0);
            assert!(spacious_m.thread_row_h > regular_m.thread_row_h);

            for m in [narrow_m, compact_m, regular_m, spacious_m] {
                let built = build_list_entries(
                    &threads,
                    ListGrouping::Sender,
                    ListOrder::Latest,
                    &expanded,
                    None,
                    &m,
                );
                assert_eq!(built.entries.len(), built.item_sizes.len());
                for (entry, sz) in built.entries.iter().zip(built.item_sizes.iter()) {
                    assert_eq!(
                        f32::from(sz.height),
                        m.height_for_entry(entry),
                        "virtual height mismatch for {entry:?}"
                    );
                }
            }
        }
    }

    #[test]
    fn active_scope_and_selection_copy_format_cleanly() {
        assert_eq!(format_selected_conversations(1), "1 conversation selected");
        assert_eq!(format_selected_conversations(3), "3 conversations selected");
        let scope = build_active_scope_parts(
            FilterMode::Attachments,
            &TimeRange::Last7Days,
            true,
            SplitKind::People,
            "invoice",
        );
        assert_eq!(
            scope,
            vec!["Has attachments", "Last 7d", "People", "\"invoice\""]
        );
    }
}
