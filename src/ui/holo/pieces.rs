//! The window cut up: everything that is neither the open message nor a
//! row of the stack, as rectangles that meet edge to edge, so each can fall
//! away on its own.

use super::camera::Rect;

/// Slivers under this are the rounding between two widgets.
const LEAST: f32 = 0.5;

/// `whole` cut along `panes`, with `holes` left out.
pub(super) fn cut(whole: Rect, panes: &[Rect], holes: &[Rect]) -> Vec<Rect> {
    let mut left = vec![whole];
    let mut pieces = Vec::new();
    for pane in panes.iter().filter_map(|p| p.clip(&whole)) {
        // What an earlier pane already took is not cut twice.
        pieces.extend(left.iter().filter_map(|r| r.clip(&pane)));
        left = left.iter().flat_map(|r| without(r, &pane)).collect();
    }
    pieces.extend(left);
    for hole in holes {
        pieces = pieces.iter().flat_map(|r| without(r, hole)).collect();
    }
    pieces.retain(|r| r.w >= LEAST && r.h >= LEAST);
    pieces
}

/// `r` less `hole`: a strip above and below it, and what is left beside it.
fn without(r: &Rect, hole: &Rect) -> Vec<Rect> {
    let Some(h) = r.clip(hole) else {
        return vec![*r];
    };
    let (right, foot) = (r.x + r.w, r.y + r.h);
    [
        Rect::new(r.x, r.y, r.w, h.y - r.y),
        Rect::new(r.x, h.y, h.x - r.x, h.h),
        Rect::new(h.x + h.w, h.y, right - h.x - h.w, h.h),
        Rect::new(r.x, h.y + h.h, r.w, foot - h.y - h.h),
    ]
    .into_iter()
    .filter(|p| p.w > 0.0 && p.h > 0.0)
    .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_pieces_and_the_holes_make_up_the_window() {
        let whole = Rect::new(0.0, 0.0, 1400.0, 900.0);
        let panes = [
            Rect::new(0.0, 0.0, 260.0, 900.0),
            Rect::new(260.0, 0.0, 380.0, 900.0),
            Rect::new(641.0, 0.0, 759.0, 900.0),
        ];
        let holes = [
            Rect::new(266.0, 47.0, 368.0, 80.0),
            Rect::new(266.0, 140.0, 368.0, 80.0),
            Rect::new(641.0, 47.0, 759.0, 853.0),
        ];
        let pieces = cut(whole, &panes, &holes);
        let area = |rs: &[Rect]| rs.iter().map(|r| r.w * r.h).sum::<f32>();
        assert_eq!(area(&pieces) + area(&holes), 1400.0 * 900.0);
        for (i, a) in pieces.iter().enumerate() {
            for b in pieces[i + 1..].iter().chain(&holes) {
                assert!(a.clip(b).is_none(), "{a:?} over {b:?}");
            }
        }
        assert!(pieces.contains(&panes[0]));
    }
}
