//! Markdown is the undoable document. Decorations never rewrite the input during IME,
//! paste, or cursor movement. Offsets (including those for RTL text) are UTF-8 bytes.
use std::ops::Range;

use crate::ui::tokens::{S2Tokens, WEIGHT_BOLD};
use gpui_kit::component::input::TextDecoration;
use gpui_kit::{FontStyle, HighlightStyle, UnderlineStyle, px};

fn marks<'a>(line: &'a str, marker: &'a str) -> impl Iterator<Item = Range<usize>> + 'a {
    let mut open = None;
    let mut skip = false;
    line.match_indices(marker).filter_map(move |(index, _)| {
        if marker == "*" {
            if skip {
                skip = false;
                return None;
            }
            if line[index..].starts_with("**") {
                skip = true;
                return None;
            }
        }
        if let Some(start) = open.take() {
            return Some(start..index);
        }
        open = Some(index + marker.len());
        None
    })
}

pub(super) fn mark_at(text: &str, sel: &Range<usize>, marker: &str) -> Option<Range<usize>> {
    let start = text[..sel.start].rfind('\n').map_or(0, |n| n + 1);
    let line = text[start..].split('\n').next()?;
    marks(line, marker)
        .map(|r| start + r.start..start + r.end)
        .find(|r| r.start <= sel.start && r.end >= sel.end)
}

pub(super) fn toggle_mark(
    text: &str,
    sel: Range<usize>,
    marker: &str,
) -> (Range<usize>, String, Range<usize>) {
    let n = marker.len();
    if let Some(inner) = mark_at(text, &sel, marker) {
        if sel.is_empty() && inner.end == sel.end && !inner.is_empty() {
            let end = inner.end + n;
            return (end..end, String::new(), end..end);
        }
        // Split a partially selected run so its unselected portions retain their style.
        if !sel.is_empty() && sel != inner {
            let before = &text[inner.start..sel.start];
            let after = &text[sel.end..inner.end];
            let mut result = String::new();
            if !before.is_empty() {
                result.push_str(&format!("{marker}{before}{marker}"));
            }
            let start = inner.start - n + result.len();
            result.push_str(&text[sel.clone()]);
            if !after.is_empty() {
                result.push_str(&format!("{marker}{after}{marker}"));
            }
            return (
                inner.start - n..inner.end + n,
                result,
                start..start + sel.len(),
            );
        }
        let start = sel.start - n;
        return (
            inner.start - n..inner.end + n,
            text[inner].to_owned(),
            start..sel.end - n,
        );
    }
    let selected = &text[sel.clone()];
    let start = sel.start;
    if !selected.trim().is_empty()
        && selected.split('\n').all(|line| {
            line.is_empty()
                || (line.len() >= 2 * n && marks(line, marker).next() == Some(n..line.len() - n))
        })
    {
        let stripped = selected
            .split('\n')
            .map(|line| {
                if line.is_empty() {
                    line
                } else {
                    &line[n..line.len() - n]
                }
            })
            .collect::<Vec<_>>()
            .join("\n");
        let end = start + stripped.len();
        return (sel, stripped, start..end);
    }
    let body = selected
        .split('\n')
        .map(|line| {
            if line.is_empty() && !selected.is_empty() {
                String::new()
            } else {
                format!("{marker}{line}{marker}")
            }
        })
        .collect::<Vec<_>>()
        .join("\n");
    let range = if selected.contains('\n') {
        start..start + body.len()
    } else {
        start + n..start + n + selected.len()
    };
    (sel, body, range)
}

pub(super) fn decorations(text: &str, t: &S2Tokens) -> Vec<TextDecoration> {
    let mut styles = Vec::new();
    let mut start = 0;
    for line in text.split_inclusive('\n') {
        let end = start + line.trim_end_matches('\n').len();
        if line.starts_with('>') {
            styles.push(TextDecoration::new(
                start..end,
                HighlightStyle {
                    color: Some(t.text_secondary),
                    ..Default::default()
                },
            ));
        } else if line.starts_with("# ") || line.starts_with("## ") || line.starts_with("### ") {
            styles.push(TextDecoration::new(
                start..end,
                HighlightStyle {
                    font_weight: Some(WEIGHT_BOLD),
                    ..Default::default()
                },
            ));
        }
        for marker in ["**", "*", "__", "`"] {
            for inner in marks(line, marker) {
                let from = start + inner.start;
                let to = start + inner.end;
                let style = match marker {
                    "**" => HighlightStyle {
                        font_weight: Some(WEIGHT_BOLD),
                        ..Default::default()
                    },
                    "*" => HighlightStyle {
                        font_style: Some(FontStyle::Italic),
                        ..Default::default()
                    },
                    "__" => HighlightStyle {
                        underline: Some(UnderlineStyle {
                            thickness: px(1.),
                            ..Default::default()
                        }),
                        ..Default::default()
                    },
                    _ => HighlightStyle {
                        background_color: Some(t.selected_bg),
                        ..Default::default()
                    },
                };
                for delim in [from - marker.len()..from, to..to + marker.len()] {
                    styles.push(TextDecoration::new(
                        delim,
                        HighlightStyle {
                            color: Some(t.text_muted),
                            ..Default::default()
                        },
                    ));
                }
                styles.push(TextDecoration::new(from..to, style));
            }
        }
        start += line.len();
    }
    styles
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn utf8_selection_and_caret_toggle() {
        let (range, text, sel) = toggle_mark("π שלום", 3..11, "**");
        assert_eq!(range, 3..11);
        assert_eq!(text, "**שלום**");
        assert_eq!(sel, 5..13);
        assert_eq!(
            toggle_mark("π **שלום**", sel, "**"),
            (3..15, "שלום".into(), 3..11)
        );
        assert_eq!(toggle_mark("π", 2..2, "**"), (2..2, "****".into(), 4..4));
        assert_eq!(
            toggle_mark("π****", 4..4, "**"),
            (2..6, String::new(), 2..2)
        );
        assert_eq!(mark_at("**bold**", &(3..3), "*"), None);
    }

    #[test]
    fn toggling_a_selection_preserves_neighbors_and_blank_lines() {
        assert_eq!(
            toggle_mark("**before 中 after**", 9..12, "**"),
            (0..20, "**before **中** after**".into(), 11..14)
        );
        let text = "one\n\nשניים";
        let (_, styled, range) = toggle_mark(text, 0..text.len(), "__");
        assert_eq!(styled, "__one__\n\n__שניים__");
        assert_eq!(toggle_mark(&styled, range, "__").1, text);
    }
}
