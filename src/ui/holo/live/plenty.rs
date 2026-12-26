//! How finely a scene is drawn and how much there is in it: as Settings has
//! it, or as the card can.

use crate::config::{HoloQuality, HoloResolution};

/// What a picture may take, in milliseconds.
pub(super) const BUDGET: f32 = 7.0;
/// And what it may when Ultra was asked for, which leaves the rest of the
/// window enough of 60 pictures a second.
const ULTRA_BUDGET: f32 = 12.0;
/// A card slower than this, with as little as there is, gets a picture that
/// stands still.
const TOO_SLOW: f32 = 45.0;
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
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Plenty {
    /// The picture's pixels, a side, of the window's.
    pub(super) scale: f32,
    /// Of the stars, the grass, the reef and the leaves.
    pub(super) detail: f32,
    /// One picture is all there is time for.
    pub(super) still: bool,
}

/// How much of everything Medium has.
const MEDIUM: f32 = 0.60;

/// The least there is of everything.
const LEAST: Plenty = Plenty { scale: 0.5, detail: 0.22, still: false };

/// What a card that is no card at all has to make do with.
pub(super) const POOR: Plenty = Plenty { scale: 0.4, detail: 0.12, still: true };

/// Of the window's pixels a side, for so many lines at most. On a window that
/// stands upright they run the other way.
fn fitted((w, h): (i32, i32), lines: f32) -> f32 {
    (lines / w.min(h).max(1) as f32).min(1.0)
}

impl Plenty {
    /// Everything there is: what the card is tried with.
    pub(super) fn all(size: (i32, i32)) -> Self {
        Self { scale: fitted(size, LINES), detail: 1.0, still: false }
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
        let detail = if wants.quality == HoloQuality::Medium { MEDIUM } else { 1.0 };
        let pixels = size.0 as f32 * size.1 as f32 * scale * scale;
        // The ground and the sky are there however little stands on them.
        let ms = cost.ms * pixels / cost.pixels.max(1.0) * (0.4 + 0.6 * detail);
        let over = (if ultra { ULTRA_BUDGET } else { BUDGET } / ms.max(0.01)).min(1.0);
        let finer = if by_itself { over.sqrt().max(LEAST.scale) } else { 1.0 };
        let ms = ms * finer * finer;
        // Where fewer pixels do not help enough, there is less in it too.
        let thin = by_itself && !ultra;
        Self {
            scale: scale * finer,
            detail: if thin { (detail * BUDGET / ms.max(0.01)).clamp(LEAST.detail, detail) } else { detail },
            // Who chose the resolution wants it to move all the same.
            still: by_itself && ms > TOO_SLOW,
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
        Cost { ms: 2.0, pixels: FULL_HD }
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
        let slow = Cost { ms: 60.0, pixels: FULL_HD };
        for (resolution, scale) in [(R::Native, 1.0), (R::P1440, 2.0 / 3.0), (R::P1080, 0.5), (R::P720, 1.0 / 3.0), (R::P540, 0.25)] {
            for (quality, detail) in [(Q::Medium, MEDIUM), (Q::High, 1.0)] {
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
    fn a_slow_card_gets_less_of_what_is_left_to_it() {
        use HoloQuality as Q;
        use HoloResolution as R;
        let slow = Cost { ms: 20.0, pixels: FULL_HD };
        let size = (1920, 1080);
        let medium = Plenty::of(wants(R::Auto, Q::Medium), slow, size);
        assert!(medium.scale < 0.75 && medium.detail > 0.99 * MEDIUM && !medium.still);
        let rich = Plenty::of(wants(R::Auto, Q::High), slow, size);
        assert!(rich.scale < 0.7 && rich.detail > 0.99);
        // With less in it, it can be finer.
        assert!(medium.scale > rich.scale);
        // It thins out where that is not enough, but not Ultra, nor on a
        // resolution that was chosen.
        let slower = Cost { ms: 80.0, pixels: FULL_HD };
        for quality in [Q::Medium, Q::High] {
            let plenty = Plenty::of(wants(R::Auto, quality), slower, size);
            assert!(plenty.scale == LEAST.scale && plenty.detail < 0.4 && !plenty.still);
        }
        assert_eq!(Plenty::of(wants(R::Native, Q::High), slower, size).detail, 1.0);
        assert_eq!(Plenty::of(wants(R::Auto, Q::Ultra), slower, size).detail, 1.0);
        assert!(Plenty::of(Wants::default(), Cost { ms: 400.0, pixels: FULL_HD }, size).still);
    }
}
