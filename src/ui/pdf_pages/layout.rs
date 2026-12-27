//! Where the pages of a PDF go in the view: pure arithmetic, no widgets.

/// The room between two pages, in px.
const GAP: f64 = 12.0;
/// The most px a point of an upright page is given to fill the width: a
/// quarter over its printed size (96 px to 72 points), so an A4 or Letter
/// page is about 1000 px wide.
const READING_SCALE: f64 = 96.0 / 72.0 * 1.25;

#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Rect {
    pub(super) x: f64,
    pub(super) y: f64,
    pub(super) w: f64,
    pub(super) h: f64,
}

/// Every page's place, in px from the top left of the document.
#[derive(Default)]
pub(super) struct Layout {
    pub(super) pages: Vec<Rect>,
    pub(super) width: f64,
    pub(super) height: f64,
}

/// A spot on a page, as fractions of its width and height.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Spot {
    page: usize,
    u: f64,
    v: f64,
}

/// Px per point for a page in a view. A page that lies on its side, as a
/// slide does, is shown whole. An upright one fills the width as far as it is
/// comfortable to read, and is scrolled.
fn scale((w, h): (f64, f64), (vw, vh): (f64, f64)) -> f64 {
    let whole = (vw / w).min(vh / h);
    if h > w {
        whole.max((vw / w).min(READING_SCALE))
    } else {
        whole
    }
}

impl Layout {
    /// Pages of these `sizes`, in points, one under another in a view of
    /// `view` px, `zoom` times as large as they are to start with.
    pub(super) fn new(sizes: &[(f64, f64)], view: (f64, f64), zoom: f64) -> Layout {
        let view = (view.0.max(1.0), view.1.max(1.0));
        let shown: Vec<(f64, f64)> = sizes
            .iter()
            .map(|&page| {
                let s = scale(page, view) * zoom;
                ((page.0 * s).floor().max(1.0), (page.1 * s).floor().max(1.0))
            })
            .collect();
        let width = shown.iter().map(|p| p.0).fold(view.0, f64::max);
        let gaps = GAP * shown.len().saturating_sub(1) as f64;
        let tall = shown.iter().map(|p| p.1).sum::<f64>() + gaps;
        let height = tall.max(view.1);
        // Fewer pages than fill the view stand in the middle of it.
        let mut y = ((height - tall) / 2.0).floor();
        let pages = shown
            .into_iter()
            .map(|(w, h)| {
                let x = ((width - w) / 2.0).floor();
                let rect = Rect { x, y, w, h };
                y += h + GAP;
                rect
            })
            .collect();
        Layout {
            pages,
            width,
            height,
        }
    }

    /// The page at `y`, or the one above the gap it falls in.
    pub(super) fn page_at(&self, y: f64) -> usize {
        self.pages.partition_point(|p| p.y <= y).saturating_sub(1)
    }

    /// Whether `(x, y)` is on a page, or in the gap beneath one: a click
    /// there is not beside the document.
    pub(super) fn on_page(&self, x: f64, y: f64) -> bool {
        let (Some(first), Some(last)) = (self.pages.first(), self.pages.last()) else {
            return false;
        };
        let page = self.pages[self.page_at(y)];
        (first.y..=last.y + last.h).contains(&y) && (page.x..=page.x + page.w).contains(&x)
    }

    /// The first and last page between `top` and `bottom`.
    pub(super) fn between(&self, top: f64, bottom: f64) -> Option<(usize, usize)> {
        let first = self.pages.partition_point(|p| p.y + p.h <= top);
        let last = self
            .pages
            .partition_point(|p| p.y < bottom)
            .checked_sub(1)?;
        (first <= last).then_some((first, last))
    }

    pub(super) fn spot(&self, x: f64, y: f64) -> Option<Spot> {
        let page = self.page_at(y);
        let r = self.pages.get(page)?;
        Some(Spot {
            page,
            u: (x - r.x) / r.w,
            v: (y - r.y) / r.h,
        })
    }

    /// Where `spot`, taken from another layout of the same pages, is here.
    pub(super) fn find(&self, spot: Spot) -> Option<(f64, f64)> {
        let r = self.pages.get(spot.page)?;
        Some((r.x + spot.u * r.w, r.y + spot.v * r.h))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const A4: (f64, f64) = (595.0, 842.0);
    const SLIDE: (f64, f64) = (960.0, 540.0);

    #[test]
    fn an_upright_page_is_wide_enough_to_read_and_a_slide_is_whole() {
        let l = Layout::new(&[A4, SLIDE], (1600.0, 800.0), 1.0);
        assert_eq!(l.pages[0].w, 991.0);
        assert!(l.pages[0].h > 800.0);
        assert_eq!(l.pages[1].h, 800.0);
        assert!(l.pages[1].w <= 1600.0);
        // Never wider than a narrow view.
        let l = Layout::new(&[A4, SLIDE], (360.0, 700.0), 1.0);
        assert!(l.pages.iter().all(|p| p.w <= 360.0));
        assert_eq!(l.width, 360.0);
    }

    #[test]
    fn pages_follow_one_another_and_a_short_file_stands_in_the_middle() {
        let l = Layout::new(&[A4, A4, A4], (1600.0, 800.0), 1.0);
        for pair in l.pages.windows(2) {
            assert_eq!(pair[0].y + pair[0].h + GAP, pair[1].y);
        }
        assert_eq!(l.height, l.pages[2].y + l.pages[2].h);
        let l = Layout::new(&[(960.0, 270.0)], (960.0, 800.0), 1.0);
        assert_eq!((l.height, l.pages[0].y), (800.0, 265.0));
    }

    #[test]
    fn the_pages_in_view_are_the_ones_it_touches() {
        let l = Layout::new(&[SLIDE, SLIDE, SLIDE], (960.0, 540.0), 1.0);
        assert_eq!(l.between(0.0, 540.0), Some((0, 0)));
        assert_eq!(l.between(1.0, 553.0), Some((0, 1)));
        // From within the gap after the first page.
        assert_eq!(l.between(545.0, 1085.0), Some((1, 1)));
        assert_eq!(l.page_at(545.0), 0);
        assert_eq!(l.page_at(552.0), 1);
        assert_eq!(Layout::default().between(0.0, 100.0), None);
    }

    #[test]
    fn the_gap_between_two_pages_is_part_of_the_document() {
        let l = Layout::new(&[SLIDE, SLIDE], (1200.0, 1200.0), 1.0);
        let (first, last) = (l.pages[0], l.pages[1]);
        assert!(l.on_page(600.0, first.y + 1.0));
        assert!(l.on_page(600.0, first.y + first.h + GAP / 2.0));
        assert!(!Layout::new(&[SLIDE], (1200.0, 1200.0), 1.0).on_page(600.0, 5.0));
        assert!(!l.on_page(600.0, last.y + last.h + 5.0));
        let l = Layout::new(&[A4], (1600.0, 800.0), 1.0);
        assert!(!l.on_page(20.0, 400.0));
        assert!(!Layout::default().on_page(0.0, 0.0));
    }

    #[test]
    fn a_spot_on_a_page_is_found_again_after_a_zoom() {
        let near = Layout::new(&[A4, A4], (1600.0, 800.0), 1.0);
        let far = Layout::new(&[A4, A4], (1600.0, 900.0), 2.0);
        let page = near.pages[1];
        let spot = near
            .spot(page.x + page.w / 2.0, page.y + page.h / 4.0)
            .unwrap();
        let (x, y) = far.find(spot).unwrap();
        let page = far.pages[1];
        assert!((x - (page.x + page.w / 2.0)).abs() < 0.01);
        assert!((y - (page.y + page.h / 4.0)).abs() < 0.01);
        assert!(Layout::default().spot(0.0, 0.0).is_none());
    }
}
