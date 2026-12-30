//! How finely a scene is drawn and how much there is in it: as Settings has
//! it, or as the card can.

use crate::config::{HoloQuality, HoloResolution};

/// What a picture may take, in milliseconds.
pub(super) const BUDGET: f32 = 7.0;
/// And what it may when Ultra was asked for, which leaves the rest of the
/// window enough of 60 pictures a second.
const ULTRA_BUDGET: f32 = 12.0;
/// A card that takes longer than this over a picture with everything in it is
/// a slow one.
pub(super) const TOO_HEAVY: f32 = 3.0 * BUDGET;
/// A card slower than this, with as little as there is, gets a picture that
/// stands still.
const TOO_SLOW: f32 = 45.0;
/// One that takes no longer than this can come with every frame of a screen
/// that shows 60 a second, and leaves the window room for its own work.
const QUICK: f32 = 10.0;
/// The lines a picture has at most by itself, however many the screen has.
const LINES: f32 = 1080.0;

/// What Settings asks for.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(in crate::ui::holo) struct Wants {
    pub(in crate::ui::holo) resolution: HoloResolution,
    pub(in crate::ui::holo) quality: HoloQuality,
    /// Ultra traces rays where the card can.
    pub(in crate::ui::holo) rays: bool,
}

/// How long a picture with everything in it took, and of how many pixels.
#[derive(Clone, Copy, Debug)]
pub(super) struct Cost {
    pub(super) ms: f32,
    pub(super) pixels: f32,
    /// It took too long for High, so what goes by the card is Medium.
    pub(super) slow: bool,
}

/// How many pictures of a place at rest there are at most.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(in crate::ui::holo) enum Pace {
    /// About 30 a second.
    #[default]
    Thirty,
    /// About 60 a second.
    Sixty,
    /// One with every frame of the screen.
    Free,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Plenty {
    /// The picture's pixels, a side, of the window's.
    pub(super) scale: f32,
    /// Of the stars, the grass, the reef and the leaves.
    pub(super) detail: f32,
    /// One picture is all there is time for.
    pub(super) still: bool,
    pub(super) pace: Pace,
}

/// How much of everything Medium has.
const MEDIUM: f32 = 0.60;

/// The fewest pixels a picture gets by itself, a side, of those it should have.
const LEAST: f32 = 0.5;

/// What a card that is no card at all has to make do with.
pub(super) const POOR: Plenty = Plenty { scale: 0.4, detail: 0.12, still: true, pace: Pace::Thirty };

/// Of the window's pixels a side, for so many lines at most. On a window that
/// stands upright they run the other way.
fn fitted((w, h): (i32, i32), lines: f32) -> f32 {
    (lines / w.min(h).max(1) as f32).min(1.0)
}

impl Plenty {
    /// Everything there is: what the card is tried with.
    pub(super) fn all(size: (i32, i32)) -> Self {
        Self { scale: fitted(size, LINES), detail: 1.0, still: false, pace: Pace::Thirty }
    }

    /// For a card that is too slow for any more, whatever is asked for.
    pub(super) fn poor(size: (i32, i32)) -> Self {
        Self { scale: POOR.scale * fitted(size, LINES), ..POOR }
    }

    pub(super) fn of(wants: Wants, cost: Cost, size: (i32, i32)) -> Self {
        let ultra = wants.quality == HoloQuality::Ultra;
        let (scale, by_itself) = match wants.resolution {
            HoloResolution::Auto => (fitted(size, LINES), true),
            HoloResolution::Native => (1.0, false),
            HoloResolution::P1440 => (fitted(size, 1440.0), false),
            HoloResolution::P1080 => (fitted(size, 1080.0), false),
            HoloResolution::P720 => (fitted(size, 720.0), false),
            HoloResolution::P540 => (fitted(size, 540.0), false),
        };
        let detail = match wants.quality {
            HoloQuality::Medium => MEDIUM,
            HoloQuality::Auto if cost.slow => MEDIUM,
            _ => 1.0,
        };
        let pixels = size.0 as f32 * size.1 as f32 * scale * scale;
        // The ground and the sky are there however little stands on them.
        let ms = cost.ms * pixels / cost.pixels.max(1.0) * (0.4 + 0.6 * detail);
        let over = (if ultra { ULTRA_BUDGET } else { BUDGET } / ms.max(0.01)).min(1.0);
        let finer = if by_itself { over.sqrt().max(LEAST) } else { 1.0 };
        let ms = ms * finer * finer;
        Self {
            scale: scale * finer,
            detail,
            pace: match wants.quality {
                HoloQuality::Ultra => Pace::Free,
                // By itself it is as easy on the card as it can be.
                HoloQuality::High => Pace::Thirty,
                HoloQuality::Auto if detail == 1.0 => Pace::Thirty,
                _ if ms <= QUICK => Pace::Sixty,
                _ => Pace::Thirty,
            },
            // Who chose both wants it to move all the same.
            still: (by_itself || wants.quality == HoloQuality::Auto) && ms > TOO_SLOW,
        }
    }

    /// How often each pixel is looked at along an edge.
    pub(super) fn samples(&self) -> i32 {
        if self.detail < 0.45 { 2 } else { 4 }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const FULL_HD: f32 = 1920.0 * 1080.0;
    const FOUR_K: (i32, i32) = (3840, 2160);

    fn wants(resolution: HoloResolution, quality: HoloQuality) -> Wants {
        Wants { resolution, quality, rays: true }
    }

    fn quick() -> Cost {
        Cost { ms: 2.0, pixels: FULL_HD, slow: false }
    }

    #[test]
    fn by_itself_it_never_has_more_than_1080_lines() {
        let auto = Wants::default();
        for (size, scale) in [(FOUR_K, 0.5), ((2560, 1440), 0.75), ((1920, 1080), 1.0), ((1400, 900), 1.0), ((2160, 3840), 0.5)] {
            let plenty = Plenty::of(auto, quick(), size);
            assert_eq!((plenty.scale, plenty.detail, plenty.still), (scale, 1.0, false), "{size:?}");
        }
    }

    #[test]
    fn what_is_chosen_is_what_there_is() {
        use HoloQuality as Q;
        use HoloResolution as R;
        let slow = Cost { ms: 60.0, pixels: FULL_HD, slow: false };
        for (resolution, scale) in [(R::Native, 1.0), (R::P1440, 2.0 / 3.0), (R::P1080, 0.5), (R::P720, 1.0 / 3.0), (R::P540, 0.25)] {
            for (quality, detail) in [(Q::Medium, MEDIUM), (Q::High, 1.0), (Q::High60, 1.0)] {
                for cost in [quick(), slow] {
                    let plenty = Plenty::of(wants(resolution, quality), cost, FOUR_K);
                    assert!((plenty.scale - scale).abs() < 1e-5);
                    assert_eq!((plenty.detail, plenty.still), (detail, false));
                }
            }
        }
        // Ultra may take longer over a picture, and has all there is too.
        let (ultra, high) = (Plenty::of(wants(R::Auto, Q::Ultra), slow, FOUR_K), Plenty::of(wants(R::Auto, Q::High), slow, FOUR_K));
        assert!(ultra.scale >= high.scale && ultra.scale <= 0.5 && ultra.detail == 1.0);
        // Never more than there is on the screen.
        assert_eq!(Plenty::of(wants(R::P1440, Q::High), slow, (1400, 900)).scale, 1.0);
    }

    #[test]
    fn it_moves_as_fast_as_its_quality_says() {
        use HoloQuality as Q;
        use HoloResolution as R;
        let cost = |ms| Cost { ms, pixels: FULL_HD, slow: false };
        let pace = |resolution, quality, ms| Plenty::of(wants(resolution, quality), cost(ms), (1920, 1080)).pace;
        for quality in [Q::Medium, Q::High60] {
            assert_eq!((pace(R::Auto, quality, 2.0), pace(R::Native, quality, 2.0)), (Pace::Sixty, Pace::Sixty), "{quality:?}");
            // A slower card has fewer pixels first, and then fewer pictures.
            assert_eq!((pace(R::Auto, quality, 25.0), pace(R::Native, quality, 25.0)), (Pace::Sixty, Pace::Thirty), "{quality:?}");
            assert_eq!(pace(R::Auto, quality, 80.0), Pace::Thirty, "{quality:?}");
        }
        for ms in [2.0, 30.0, 80.0] {
            assert_eq!((pace(R::Auto, Q::Auto, ms), pace(R::Auto, Q::High, ms), pace(R::Auto, Q::Ultra, ms)), (Pace::Thirty, Pace::Thirty, Pace::Free));
        }
        // Automatic is Medium on a slow card.
        assert_eq!(Plenty::of(Wants::default(), Cost { slow: true, ..cost(22.0) }, (1920, 1080)).pace, Pace::Sixty);
        assert_eq!(Plenty::poor((1920, 1080)).pace, Pace::Thirty);
    }

    #[test]
    fn the_two_kinds_of_high_look_the_same() {
        for ms in [2.0, 20.0, 60.0] {
            let of = |quality| Plenty::of(wants(HoloResolution::Auto, quality), Cost { ms, pixels: FULL_HD, slow: false }, FOUR_K);
            let (high, faster) = (of(HoloQuality::High), of(HoloQuality::High60));
            assert_eq!(Plenty { pace: high.pace, ..faster }, high);
        }
    }

    #[test]
    fn a_slow_card_gets_less_of_what_is_left_to_it() {
        use HoloQuality as Q;
        use HoloResolution as R;
        let slow = Cost { ms: 20.0, pixels: FULL_HD, slow: false };
        let size = (1920, 1080);
        let medium = Plenty::of(wants(R::Auto, Q::Medium), slow, size);
        assert!(medium.scale < 0.75 && medium.detail > 0.99 * MEDIUM && !medium.still);
        let rich = Plenty::of(wants(R::Auto, Q::High), slow, size);
        assert!(rich.scale < 0.7 && rich.detail == 1.0);
        // With less in it, it can be finer.
        assert!(medium.scale > rich.scale);
        // By itself it is High, and Medium on a card that is slow.
        assert_eq!(Plenty::of(Wants::default(), slow, size), rich);
        let old = Cost { slow: true, ..slow };
        assert_eq!(Plenty::of(Wants::default(), old, size), medium);
        assert_eq!(Plenty::of(wants(R::Auto, Q::High), old, size), rich);
        assert!(Plenty::of(Wants::default(), Cost { ms: 400.0, pixels: FULL_HD, slow: false }, size).still);
    }
}
