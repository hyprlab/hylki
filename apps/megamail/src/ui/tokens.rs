//! Adobe Spectrum 2 color ladder, spacing, radii, typography, and surface tokens.

#![allow(dead_code)]

use gpui_kit::component::{Theme, ThemeColor, ThemeMode as GpuiThemeMode};
use gpui_kit::{
    App, BoxShadow, FontWeight, Hsla, Pixels, Window, WindowAppearance, hsla, point, px, rgb, rgba,
};

use crate::store::{
    CustomThemeColors, DEFAULT_CORNER_RADIUS, Density, ThemePreset, UiScale, UserPrefs,
    clamp_corner_radius,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ThemeMode {
    Light,
    Dark,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SurfaceLayer {
    /// Window pasteboard / deepest backing layer.
    Base,
    /// Side navigation rail and chrome (`gray_50` in light and dark).
    Layer1,
    /// Primary inbox list and reader canvas (`gray_25` light, `gray_75` dark).
    Layer2,
    /// Floating popovers, command palette, modals, and toasts (`Layer2` + S2 shadow).
    Elevated,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Attention {
    Low,
    Medium,
    High,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ButtonTone {
    Quiet,
    Secondary,
    Primary,
    Accent,
    Negative,
}

// Geometric relational spacing scale (px).
pub const SP_2: f32 = 2.0;
pub const SP_4: f32 = 4.0;
pub const SP_6: f32 = 6.0;
pub const SP_8: f32 = 8.0;
pub const SP_12: f32 = 12.0;
pub const SP_16: f32 = 16.0;
pub const SP_24: f32 = 24.0;
pub const SP_32: f32 = 32.0;

// Spectrum 2 object corner radii (px).
pub const RADIUS_SM: f32 = 4.0;
pub const RADIUS_MD: f32 = 8.0;
pub const RADIUS_CONTAINER: f32 = 12.0;
pub const RADIUS_CARD: f32 = 16.0;
pub const RADIUS_PILL: f32 = 9999.0;

// 4-weight typography scale only (Regular 400, Medium 500, Bold 700, ExtraBold 800).
pub const WEIGHT_REGULAR: FontWeight = FontWeight::NORMAL;
pub const WEIGHT_MEDIUM: FontWeight = FontWeight::MEDIUM;
pub const WEIGHT_BOLD: FontWeight = FontWeight::BOLD;
pub const WEIGHT_EXTRABOLD: FontWeight = FontWeight::EXTRA_BOLD;

// Semantic type sizes (px).
pub const TYPE_HEADING: f32 = 20.0;
pub const TYPE_TITLE_M: f32 = 15.0;
pub const TYPE_TITLE_S: f32 = 13.0;
pub const TYPE_BODY: f32 = 13.5;
pub const TYPE_BODY_S: f32 = 12.0;
pub const TYPE_DETAIL: f32 = 11.0;

/// Compute a concentric inner corner radius from an outer radius and gap.
#[inline]
pub fn nested_radius(outer: f32, gap: f32) -> Pixels {
    px((outer - gap).max(0.0))
}

#[inline]
fn hex(value: u32) -> Hsla {
    rgb(value).into()
}

#[inline]
fn hex_alpha(value: u32, alpha: u8) -> Hsla {
    rgba((value << 8) | u32::from(alpha)).into()
}

/// Complete resolved Adobe Spectrum 2 / Superhuman token set for a theme preset, mode,
/// density, UI scale, and corner rounding.
#[derive(Clone, Copy, Debug)]
pub struct S2Tokens {
    pub mode: ThemeMode,
    pub preset: ThemePreset,
    pub density: Density,
    pub ui_scale: UiScale,
    pub corner_radius: f32,
    pub gray_25: Hsla,
    pub gray_50: Hsla,
    pub gray_75: Hsla,
    pub gray_100: Hsla,
    pub gray_200: Hsla,
    pub gray_300: Hsla,
    pub gray_400: Hsla,
    pub gray_500: Hsla,
    pub gray_600: Hsla,
    pub gray_700: Hsla,
    pub gray_800: Hsla,
    pub gray_900: Hsla,
    pub accent: Hsla,
    pub accent_hover: Hsla,
    pub accent_soft: Hsla,
    pub on_accent: Hsla,
    pub negative: Hsla,
    pub negative_soft: Hsla,
    pub notice: Hsla,
    pub notice_soft: Hsla,
    pub positive: Hsla,
    pub positive_soft: Hsla,
    pub informative: Hsla,
    pub border: Hsla,
    pub border_strong: Hsla,
    pub text_primary: Hsla,
    pub text_secondary: Hsla,
    pub text_muted: Hsla,
    pub selected_bg: Hsla,
    pub selected_fg: Hsla,
    pub hover_bg: Hsla,
    pub active_bg: Hsla,
}

impl S2Tokens {
    pub fn for_mode(mode: ThemeMode) -> Self {
        Self::for_preset(
            mode,
            ThemePreset::Spectrum,
            Density::Comfortable,
            UiScale::Default,
        )
    }

    pub fn for_preset(
        mode: ThemeMode,
        preset: ThemePreset,
        density: Density,
        ui_scale: UiScale,
    ) -> Self {
        let (grays, accent_set, status, overlays) = match (preset, mode) {
            (ThemePreset::Spectrum, ThemeMode::Light) => (
                [
                    0xFFFFFF, 0xF8F8F8, 0xF3F3F3, 0xE9E9E9, 0xE1E1E1, 0xDADADA, 0xC6C6C6, 0x8F8F8F,
                    0x636363, 0x505050, 0x292929, 0x131313,
                ],
                (0x1473E6, 0x0D66D0, 0x1F, 0xFFFFFF),
                (
                    0xC9252D, 0x1C, 0xB45309, 0xD97706, 0x1F, 0x0E704F, 0x12805C, 0x1C, 0x0265DC,
                ),
                (0x000000, 0x0C, 0x16),
            ),
            (ThemePreset::Spectrum, ThemeMode::Dark) => (
                [
                    0x111111, 0x1D1D1D, 0x242424, 0x2C2C2C, 0x393939, 0x494949, 0x5C5C5C, 0x787878,
                    0x9A9A9A, 0xC2C2C2, 0xEBEBEB, 0xFFFFFF,
                ],
                (0x4F92FF, 0x6AA3FF, 0x26, 0x0D1117),
                (
                    0xF87171, 0x26, 0xFBBF24, 0xFBBF24, 0x24, 0x34D399, 0x34D399, 0x24, 0x60A5FA,
                ),
                (0xFFFFFF, 0x10, 0x1A),
            ),
            // Superhuman Mail inspired: crisp cool porcelain / deep obsidian-indigo + electric indigo accent
            (ThemePreset::Superhuman, ThemeMode::Light) => (
                [
                    0xFFFFFF, 0xF6F7FB, 0xEFF1F7, 0xE4E7F2, 0xD9DDE9, 0xCCD1E0, 0xB6BDD1, 0x828AA1,
                    0x575F75, 0x41485C, 0x1E2230, 0x0E1018,
                ],
                (0x4F46E5, 0x4338CA, 0x1E, 0xFFFFFF),
                (
                    0xDC2626, 0x1C, 0xB45309, 0xD97706, 0x1F, 0x047857, 0x10B981, 0x1C, 0x4F46E5,
                ),
                (0x1E1B4B, 0x0B, 0x15),
            ),
            (ThemePreset::Superhuman, ThemeMode::Dark) => (
                [
                    0x0B0C12, 0x12141E, 0x181B27, 0x222638, 0x2E3349, 0x3E4460, 0x535B7D, 0x747CA0,
                    0x9BA3C4, 0xC5CBE2, 0xECEFF9, 0xFFFFFF,
                ],
                (0x818CF8, 0xA5B4FC, 0x28, 0x0B0C12),
                (
                    0xFB7185, 0x28, 0xFBBF24, 0xFBBF24, 0x24, 0x34D399, 0x34D399, 0x24, 0x818CF8,
                ),
                (0xE0E7FF, 0x10, 0x1A),
            ),
            // Editorial Paper: warm linen & ink in light mode, warm espresso charcoal in dark mode
            (ThemePreset::Paper, ThemeMode::Light) => (
                [
                    0xFBF9F5, 0xF4F0E8, 0xECE6DC, 0xE2DAD0, 0xD7CEC2, 0xC9BFB1, 0xB4A999, 0x847A6D,
                    0x5C5449, 0x463F36, 0x24201B, 0x12100D,
                ],
                (0x0F766E, 0x115E59, 0x1D, 0xFFFFFF),
                (
                    0xC2410C, 0x1C, 0xB45309, 0xD97706, 0x1F, 0x15803D, 0x16A34A, 0x1C, 0x0F766E,
                ),
                (0x24201B, 0x0B, 0x14),
            ),
            (ThemePreset::Paper, ThemeMode::Dark) => (
                [
                    0x12100E, 0x1A1714, 0x221E1A, 0x2D2822, 0x3B342D, 0x4D443B, 0x62574C, 0x807468,
                    0xA4988B, 0xCBC1B6, 0xEFEAE4, 0xFDFBF8,
                ],
                (0x2DD4BF, 0x5EEAD4, 0x26, 0x0C1614),
                (
                    0xFB923C, 0x26, 0xFBBF24, 0xFBBF24, 0x24, 0x4ADE80, 0x4ADE80, 0x24, 0x38BDF8,
                ),
                (0xF5EFE6, 0x10, 0x1A),
            ),
            // Midnight: cool frost light / pure OLED deep slate + electric sky dark
            (ThemePreset::Midnight, ThemeMode::Light) => (
                [
                    0xFFFFFF, 0xF4F7FA, 0xEBF0F6, 0xE0E7F0, 0xD2DCE8, 0xC2CFDF, 0xA9BAD0, 0x7A8EA6,
                    0x516278, 0x3D4C60, 0x1B2634, 0x0B131E,
                ],
                (0x0369A1, 0x075985, 0x1E, 0xFFFFFF),
                (
                    0xDC2626, 0x1C, 0xB45309, 0xD97706, 0x1F, 0x0F766E, 0x14B8A6, 0x1C, 0x0284C7,
                ),
                (0x0B131E, 0x0B, 0x15),
            ),
            (ThemePreset::Midnight, ThemeMode::Dark) | (ThemePreset::Custom, ThemeMode::Dark) => (
                [
                    0x070A0F, 0x0E131B, 0x141B26, 0x1D2635, 0x2A3649, 0x3A4961, 0x4E617E, 0x7085A3,
                    0x97ABC8, 0xC2D1E6, 0xEAF1FA, 0xFFFFFF,
                ],
                (0x38BDF8, 0x7DD3FC, 0x26, 0x071019),
                (
                    0xF87171, 0x26, 0xFBBF24, 0xFBBF24, 0x24, 0x34D399, 0x34D399, 0x24, 0x38BDF8,
                ),
                (0xE0F2FE, 0x10, 0x1A),
            ),
            (ThemePreset::Custom, ThemeMode::Light) => (
                [
                    0xFFFFFF, 0xF5F6FA, 0xECEEF5, 0xE2E5F0, 0xD4D8E6, 0xC3C9DC, 0xABB3CB, 0x7B84A0,
                    0x535C77, 0x3E465E, 0x1D2232, 0x0D1019,
                ],
                (0x5B52F0, 0x4940D8, 0x1E, 0xFFFFFF),
                (
                    0xDC2626, 0x1C, 0xB45309, 0xD97706, 0x1F, 0x047857, 0x10B981, 0x1C, 0x5B52F0,
                ),
                (0x1D2232, 0x0B, 0x15),
            ),
        };
        let g = grays.map(hex);
        let (acc, acc_h, acc_a, on_acc) = accent_set;
        let (neg, neg_a, not, not_s, not_a, pos, pos_s, pos_a, info) = status;
        let (ov, hov_a, act_a) = overlays;
        Self {
            mode,
            preset,
            density,
            ui_scale,
            corner_radius: RADIUS_MD,
            gray_25: g[0],
            gray_50: g[1],
            gray_75: g[2],
            gray_100: g[3],
            gray_200: g[4],
            gray_300: g[5],
            gray_400: g[6],
            gray_500: g[7],
            gray_600: g[8],
            gray_700: g[9],
            gray_800: g[10],
            gray_900: g[11],
            accent: hex(acc),
            accent_hover: hex(acc_h),
            accent_soft: hex_alpha(acc, acc_a),
            on_accent: hex(on_acc),
            negative: hex(neg),
            negative_soft: hex_alpha(neg, neg_a),
            notice: hex(not),
            notice_soft: hex_alpha(not_s, not_a),
            positive: hex(pos),
            positive_soft: hex_alpha(pos_s, pos_a),
            informative: hex(info),
            border: g[4],
            border_strong: g[6],
            text_primary: g[10],
            text_secondary: g[9],
            text_muted: g[8],
            selected_bg: g[3],
            selected_fg: g[11],
            hover_bg: hex_alpha(ov, hov_a),
            active_bg: hex_alpha(ov, act_a),
        }
    }

    /// Build a custom Spectrum 2 token palette from user-chosen hex colors with automatic
    /// luminance-derived surface ladder, accessible accent text, and subtle hover/active overlays.
    pub fn from_custom(custom: &CustomThemeColors, density: Density, ui_scale: UiScale) -> Self {
        Self::from_custom_with_radius(custom, DEFAULT_CORNER_RADIUS, density, ui_scale)
    }

    /// Build a custom Spectrum 2 token palette with an explicit corner radius (`0..=24` px).
    pub fn from_custom_with_radius(
        custom: &CustomThemeColors,
        corner_radius: u8,
        density: Density,
        ui_scale: UiScale,
    ) -> Self {
        let canvas = parse_css_color(&custom.bg_canvas).unwrap_or_else(|| hex(0x14161F));
        let surface = parse_css_color(&custom.bg_surface).unwrap_or_else(|| hex(0x1C1F2B));
        let accent = parse_css_color(&custom.accent).unwrap_or_else(|| hex(0x7C6FFF));
        let ink = parse_css_color(&custom.text_primary).unwrap_or_else(|| hex(0xF3F4F8));
        let border = parse_css_color(&custom.border).unwrap_or_else(|| hex(0x2E3347));

        let is_dark = relative_luminance(surface) < 0.42;
        let mode = if is_dark {
            ThemeMode::Dark
        } else {
            ThemeMode::Light
        };
        let mut t = Self::for_preset(mode, ThemePreset::Custom, density, ui_scale);
        t.corner_radius = f32::from(clamp_corner_radius(corner_radius));

        let selected_bg = mix_hsla(surface, ink, if is_dark { 0.11 } else { 0.08 });
        let secondary_text = adaptive_text_mix(surface, canvas, selected_bg, ink, 0.84, 4.5);
        let muted_text = adaptive_text_mix(surface, canvas, selected_bg, ink, 0.68, 4.5);
        let extreme = if is_dark {
            hex(0xFFFFFF)
        } else {
            hex(0x000000)
        };

        t.gray_50 = canvas;
        t.gray_200 = border;
        t.gray_300 = mix_hsla(border, ink, 0.12);
        t.gray_400 = mix_hsla(border, ink, 0.25);
        t.gray_500 = mix_hsla(surface, ink, 0.45);
        t.gray_600 = muted_text;
        t.gray_700 = secondary_text;
        t.gray_800 = ink;
        t.gray_900 = mix_hsla(ink, extreme, 0.35);
        if is_dark {
            t.gray_25 = mix_hsla(canvas, hex(0x000000), 0.25);
            t.gray_75 = surface;
            t.gray_100 = mix_hsla(surface, border, 0.48);
            t.hover_bg = ink.opacity(0.07);
            t.active_bg = hex(0x000000).opacity(0.42);
        } else {
            t.gray_25 = surface;
            t.gray_75 = mix_hsla(canvas, border, 0.35);
            t.gray_100 = mix_hsla(canvas, border, 0.65);
            t.hover_bg = ink.opacity(0.06);
            t.active_bg = hex(0x000000).opacity(0.24);
        }

        t.accent = accent;
        t.accent_hover = mix_hsla(accent, extreme, 0.14);
        t.accent_soft = accent.opacity(if is_dark { 0.18 } else { 0.14 });
        t.on_accent = pick_on_accent(accent);
        t.border = border;
        t.border_strong = t.gray_400;
        t.text_primary = t.gray_800;
        t.text_secondary = t.gray_700;
        t.text_muted = t.gray_600;
        t.selected_bg = selected_bg;
        t.selected_fg = t.gray_900;
        t
    }

    pub fn from_prefs(window: &Window, prefs: &UserPrefs) -> Self {
        let radius = clamp_corner_radius(prefs.corner_radius);
        if prefs.theme_preset == ThemePreset::Custom {
            return Self::from_custom_with_radius(
                &prefs.custom_theme,
                radius,
                prefs.density,
                prefs.ui_scale,
            );
        }
        let is_dark = prefs.dark_mode.unwrap_or_else(|| {
            matches!(
                window.appearance(),
                WindowAppearance::Dark | WindowAppearance::VibrantDark
            )
        });
        let mut t = Self::for_preset(
            if is_dark {
                ThemeMode::Dark
            } else {
                ThemeMode::Light
            },
            prefs.theme_preset,
            prefs.density,
            prefs.ui_scale,
        );
        t.corner_radius = f32::from(radius);
        t
    }

    /// Snapshot this resolved token palette as editable [`CustomThemeColors`].
    pub fn to_custom_colors(&self) -> CustomThemeColors {
        CustomThemeColors {
            bg_canvas: hsla_to_hex_upper(self.surface(SurfaceLayer::Layer1)),
            bg_surface: hsla_to_hex_upper(self.surface(SurfaceLayer::Layer2)),
            accent: hsla_to_hex_upper(self.accent),
            text_primary: hsla_to_hex_upper(self.text_primary),
            border: hsla_to_hex_upper(self.border),
        }
    }

    #[inline]
    fn scaled_radius(&self, mult: f32, min_nz: f32, max: f32) -> f32 {
        let r = self.corner_radius.clamp(0.0, 24.0);
        if r <= 0.0 {
            0.0
        } else {
            (r * mult).clamp(min_nz, max).round()
        }
    }

    /// Small control corner radius derived from [`Self::corner_radius`] (`4px` at default `8px`).
    #[inline]
    pub fn radius_sm(&self) -> f32 {
        self.scaled_radius(0.5, 2.0, 12.0)
    }

    /// Standard control/button/input corner radius (`8px` at default `8px`).
    #[inline]
    pub fn radius_md(&self) -> f32 {
        self.corner_radius.clamp(0.0, 24.0).round()
    }

    /// Container/popover/modal corner radius (`12px` at default `8px`).
    #[inline]
    pub fn radius_container(&self) -> f32 {
        self.scaled_radius(1.5, 2.0, 24.0)
    }

    /// Large card corner radius (`16px` at default `8px`).
    #[inline]
    pub fn radius_card(&self) -> f32 {
        self.scaled_radius(2.0, 4.0, 28.0)
    }

    /// Evaluate WCAG AA contrast across text, muted text, hover, selection, accent, and focus.
    pub fn validate_contrast(&self) -> ThemeContrastReport {
        let layer1 = self.surface(SurfaceLayer::Layer1);
        let layer2 = self.surface(SurfaceLayer::Layer2);
        let hover_bg = composite_over(self.hover_bg, layer2);
        let sel_bg = composite_over(self.selected_bg, layer2);
        let pairs = [
            ("Text on surface", self.text_primary, layer2, 4.5),
            ("Text on sidebar", self.text_primary, layer1, 4.5),
            ("Muted on surface", self.text_muted, layer2, 4.5),
            ("Muted on sidebar", self.text_muted, layer1, 4.5),
            ("Text on hover", self.text_primary, hover_bg, 4.5),
            ("Text on selection", self.selected_fg, sel_bg, 4.5),
            ("Muted on selection", self.text_muted, sel_bg, 4.5),
            ("Button on accent", self.on_accent, self.accent, 4.5),
            ("Accent & focus", self.accent, layer2, 3.0),
        ];
        ThemeContrastReport {
            checks: pairs
                .into_iter()
                .map(|(role, fg, bg, req)| ContrastCheck::new(role, contrast_ratio(fg, bg), req))
                .collect(),
        }
    }

    /// Preview swatch `(surface_bg, elevated_bg, accent)` for a theme preset card in Settings.
    pub fn preset_swatch_for(
        mode: ThemeMode,
        preset: ThemePreset,
        custom: &CustomThemeColors,
    ) -> (Hsla, Hsla, Hsla) {
        let t = if preset == ThemePreset::Custom {
            Self::from_custom(custom, Density::Comfortable, UiScale::Default)
        } else {
            Self::for_preset(mode, preset, Density::Comfortable, UiScale::Default)
        };
        (
            t.surface(SurfaceLayer::Layer1),
            t.surface(SurfaceLayer::Layer2),
            t.accent,
        )
    }

    #[inline]
    pub fn scale(&self) -> f32 {
        self.ui_scale.factor()
    }

    #[inline]
    pub fn text(&self, base: f32) -> f32 {
        (base * self.scale()).round()
    }

    #[inline]
    pub fn sp(&self, base: f32) -> f32 {
        (base * self.density.space_factor() * self.scale())
            .max(2.0)
            .round()
    }

    // 4-step semantic proximity ladder (`gap_bond < gap_peer < gap_group < gap_section`).
    /// Tightest bond: binds sender + verification + identity, icon↔label (`4px` base).
    #[inline]
    pub fn gap_bond(&self) -> f32 {
        self.sp(4.0)
    }

    /// Separates peer actions inside one cluster or avatar↔text column (`6px` base).
    #[inline]
    pub fn gap_peer(&self) -> f32 {
        self.sp(6.0)
    }

    /// Separates header, body, and attachments within a message or card (`10px` base).
    #[inline]
    pub fn gap_group(&self) -> f32 {
        self.sp(10.0)
    }

    /// Separates messages and unrelated action clusters (`16px` base).
    #[inline]
    pub fn gap_section(&self) -> f32 {
        self.sp(16.0)
    }

    /// Normalized horizontal cell/bar padding (tighter Superhuman-grade rhythm).
    #[inline]
    pub fn pad_x(&self) -> f32 {
        let base = match self.density {
            Density::Compact => 8.0,
            Density::Comfortable => 10.0,
            Density::Spacious => 14.0,
        };
        (base * self.scale()).round()
    }

    /// Normalized vertical row/card padding.
    #[inline]
    pub fn pad_y(&self) -> f32 {
        let base = match self.density {
            Density::Compact => 4.0,
            Density::Comfortable => 6.0,
            Density::Spacious => 9.0,
        };
        (base * self.scale()).round()
    }

    /// Thread row height derived from 2-line typography metrics (`TITLE_S` + `BODY_S`),
    /// floored by the leading avatar slot + vertical padding.
    #[inline]
    pub fn row_height(&self) -> f32 {
        let line_h = self.text(TYPE_TITLE_S) * 1.35
            + self.text(TYPE_BODY_S) * 1.35
            + 2.0
            + self.pad_y() * 2.0;
        let avatar_floor = self.avatar_row_size() + self.pad_y() * 2.0;
        line_h.max(avatar_floor).round()
    }

    #[inline]
    pub fn date_header_height(&self) -> f32 {
        let base = match self.density {
            Density::Compact => 22.0,
            Density::Comfortable => 25.0,
            Density::Spacious => 30.0,
        };
        (base * self.scale()).round()
    }

    #[inline]
    pub fn nav_item_height(&self) -> f32 {
        let base = match self.density {
            Density::Compact => 26.0,
            Density::Comfortable => 30.0,
            Density::Spacious => 36.0,
        };
        (base * self.scale()).round()
    }

    #[inline]
    pub fn toolbar_height(&self) -> f32 {
        let base = match self.density {
            Density::Compact => 36.0,
            Density::Comfortable => 40.0,
            Density::Spacious => 46.0,
        };
        (base * self.scale()).round()
    }

    #[inline]
    pub fn avatar_row_size(&self) -> f32 {
        let base = match self.density {
            Density::Compact => 26.0,
            Density::Comfortable => 30.0,
            Density::Spacious => 36.0,
        };
        (base * self.scale()).round()
    }

    #[inline]
    pub fn reader_max_w(&self) -> f32 {
        let base = match self.density {
            Density::Compact => 760.0,
            Density::Comfortable => 780.0,
            Density::Spacious => 840.0,
        };
        (base * self.scale()).round()
    }

    #[inline]
    pub fn surface(&self, layer: SurfaceLayer) -> Hsla {
        match (self.mode, layer) {
            (ThemeMode::Light, SurfaceLayer::Base) => self.gray_75,
            (ThemeMode::Light, SurfaceLayer::Layer1) => self.gray_50,
            (ThemeMode::Light, SurfaceLayer::Layer2 | SurfaceLayer::Elevated) => self.gray_25,
            (ThemeMode::Dark, SurfaceLayer::Base) => self.gray_25,
            (ThemeMode::Dark, SurfaceLayer::Layer1) => self.gray_50,
            (ThemeMode::Dark, SurfaceLayer::Layer2 | SurfaceLayer::Elevated) => self.gray_75,
        }
    }

    /// Two-tier Spectrum 2 elevation shadow, used strictly for `SurfaceLayer::Elevated`.
    pub fn shadow_elevated(&self) -> Vec<BoxShadow> {
        let (key_alpha, ambient_alpha) = match self.mode {
            ThemeMode::Light => (0.14, 0.08),
            ThemeMode::Dark => (0.48, 0.28),
        };
        vec![
            BoxShadow {
                color: hsla(0.0, 0.0, 0.0, key_alpha),
                offset: point(px(0.0), px(8.0)),
                blur_radius: px(20.0),
                spread_radius: px(-4.0),
                inset: false,
            },
            BoxShadow {
                color: hsla(0.0, 0.0, 0.0, ambient_alpha),
                offset: point(px(0.0), px(2.0)),
                blur_radius: px(6.0),
                spread_radius: px(0.0),
                inset: false,
            },
        ]
    }

    /// Map every semantic token role onto GPUI Kit's [`ThemeColor`] in one shared adapter.
    pub fn apply_colors_to_gpui(&self, c: &mut ThemeColor) {
        let t = *self;
        let canvas = t.surface(SurfaceLayer::Layer2);
        let sidebar = t.surface(SurfaceLayer::Layer1);
        let elevated = t.surface(SurfaceLayer::Elevated);
        let danger_fg = pick_on_accent(t.negative);
        let warning_fg = pick_on_accent(t.notice);
        let success_fg = pick_on_accent(t.positive);
        let info_fg = pick_on_accent(t.informative);
        let danger_hover = mix_hsla(
            t.negative,
            if t.mode == ThemeMode::Dark {
                hex(0xFFFFFF)
            } else {
                hex(0x000000)
            },
            0.12,
        );
        let switch_thumb = if t.mode == ThemeMode::Dark {
            t.gray_900
        } else {
            t.gray_25
        };

        c.background = canvas;
        c.foreground = t.text_primary;
        c.border = t.border;
        c.input = t.border_strong;
        c.ring = t.accent;
        c.caret = t.accent;
        c.drag_border = t.accent;
        c.drop_target = t.accent_soft;
        c.overlay = t.active_bg;
        c.accordion = canvas;
        c.group_box = sidebar;
        c.group_box_foreground = t.text_primary;
        c.title_bar = sidebar;
        c.title_bar_border = t.border;
        c.status_bar = sidebar;
        c.status_bar_border = t.border;

        c.link = t.accent;
        c.link_hover = t.accent_hover;
        c.link_active = t.accent_hover;
        c.primary = t.accent;
        c.primary_hover = t.accent_hover;
        c.primary_active = t.accent_hover;
        c.primary_foreground = t.on_accent;

        c.button = canvas;
        c.button_foreground = t.text_primary;
        c.button_hover = t.hover_bg;
        c.button_active = t.active_bg;
        c.button_primary = t.accent;
        c.button_primary_hover = t.accent_hover;
        c.button_primary_active = t.accent_hover;
        c.button_primary_foreground = t.on_accent;
        c.secondary = t.gray_100;
        c.secondary_hover = t.gray_200;
        c.secondary_active = t.gray_300;
        c.secondary_foreground = t.text_primary;
        c.button_secondary = t.gray_100;
        c.button_secondary_hover = t.gray_200;
        c.button_secondary_active = t.gray_300;
        c.button_secondary_foreground = t.text_primary;

        c.muted = t.gray_100;
        c.muted_foreground = t.text_muted;
        c.accent = t.selected_bg;
        c.accent_foreground = t.selected_fg;
        c.popover = elevated;
        c.popover_foreground = t.text_primary;

        c.sidebar = sidebar;
        c.sidebar_foreground = t.text_primary;
        c.sidebar_border = t.border;
        c.sidebar_accent = t.selected_bg;
        c.sidebar_accent_foreground = t.selected_fg;
        c.sidebar_primary = t.accent;
        c.sidebar_primary_foreground = t.on_accent;

        c.tab = sidebar;
        c.tab_bar = sidebar;
        c.tab_bar_segmented = t.gray_100;
        c.tab_active = t.selected_bg;
        c.tab_active_foreground = t.selected_fg;
        c.tab_foreground = t.text_secondary;

        c.list = canvas;
        c.list_even = sidebar;
        c.list_head = sidebar;
        c.list_hover = t.hover_bg;
        c.list_active = t.selected_bg;
        c.list_active_border = t.border_strong;
        c.list_highlight_foreground = t.accent;

        c.table = canvas;
        c.table_even = sidebar;
        c.table_head = sidebar;
        c.table_head_foreground = t.text_secondary;
        c.table_foot = sidebar;
        c.table_foot_foreground = t.text_secondary;
        c.table_hover = t.hover_bg;
        c.table_active = t.selected_bg;
        c.table_active_border = t.border_strong;
        c.table_row_border = t.border;

        c.switch = t.gray_200;
        c.switch_thumb = switch_thumb;
        c.slider_bar = t.accent;
        c.slider_thumb = switch_thumb;
        c.progress_bar = t.accent;
        c.skeleton = t.gray_100;
        c.selection = t.accent_soft;

        c.danger = t.negative;
        c.danger_hover = danger_hover;
        c.danger_active = danger_hover;
        c.danger_foreground = danger_fg;
        c.button_danger = t.negative;
        c.button_danger_hover = danger_hover;
        c.button_danger_active = danger_hover;
        c.button_danger_foreground = danger_fg;

        c.warning = t.notice;
        c.warning_hover = t.notice;
        c.warning_active = t.notice;
        c.warning_foreground = warning_fg;
        c.button_warning = t.notice;
        c.button_warning_hover = t.notice;
        c.button_warning_active = t.notice;
        c.button_warning_foreground = warning_fg;

        c.success = t.positive;
        c.success_hover = t.positive;
        c.success_active = t.positive;
        c.success_foreground = success_fg;
        c.button_success = t.positive;
        c.button_success_hover = t.positive;
        c.button_success_active = t.positive;
        c.button_success_foreground = success_fg;

        c.info = t.informative;
        c.info_hover = t.informative;
        c.info_active = t.informative;
        c.info_foreground = info_fg;
        c.button_info = t.informative;
        c.button_info_hover = t.informative;
        c.button_info_active = t.informative;
        c.button_info_foreground = info_fg;

        c.scrollbar = sidebar;
        c.scrollbar_thumb = t.gray_400;
        c.scrollbar_thumb_hover = t.gray_500;
    }

    fn gpui_mode(&self) -> GpuiThemeMode {
        match self.mode {
            ThemeMode::Light => GpuiThemeMode::Light,
            ThemeMode::Dark => GpuiThemeMode::Dark,
        }
    }

    /// Apply mode, rounding, typography scale, and full color roles to a GPUI Kit [`Theme`].
    pub fn apply_to_gpui_theme(&self, theme: &mut Theme) {
        theme.mode = self.gpui_mode();
        theme.radius = px(self.radius_md());
        theme.radius_lg = px(self.radius_container());
        theme.font_size = px(self.text(TYPE_BODY));
        theme.mono_font_size = px(self.text(TYPE_BODY_S));
        self.apply_colors_to_gpui(&mut theme.colors);
    }

    /// Return `true` if ANY synced GPUI Kit theme property (mode, radius, scale, or any mapped
    /// color including text-only or border-only edits) differs from `current`.
    pub fn gpui_theme_needs_sync(&self, current: &Theme) -> bool {
        let target_mode = self.gpui_mode();
        if current.mode != target_mode
            || current.radius != px(self.radius_md())
            || current.radius_lg != px(self.radius_container())
            || current.font_size != px(self.text(TYPE_BODY))
            || current.mono_font_size != px(self.text(TYPE_BODY_S))
        {
            return true;
        }
        let mut expected = current.colors;
        self.apply_colors_to_gpui(&mut expected);
        current.colors != expected
    }

    /// Synchronize `gpui_kit::component::Theme` with this Spectrum 2 palette without skipping
    /// single-token edits or causing redundant redraw loops.
    pub fn sync_gpui_theme(&self, _window: &mut Window, cx: &mut App) {
        let target_mode = self.gpui_mode();
        if cx.has_global::<Theme>() && !self.gpui_theme_needs_sync(Theme::global(cx)) {
            return;
        }
        if !cx.has_global::<Theme>() || Theme::global(cx).mode != target_mode {
            Theme::change(target_mode, None, cx);
        }
        Theme::update(cx, |theme| self.apply_to_gpui_theme(theme));
    }
}

/// Convert packed 8-bit RGBA components into GPUI `Hsla` (kept inside `ui/tokens.rs`
/// so `src/views/` never embeds raw color constructors).
#[inline]
pub fn rgba_u8(r: u8, g: u8, b: u8, a: u8) -> Hsla {
    let val = (u32::from(r) << 24) | (u32::from(g) << 16) | (u32::from(b) << 8) | u32::from(a);
    rgba(val).into()
}

/// Single WCAG contrast verification entry.
#[derive(Clone, Debug, PartialEq)]
pub struct ContrastCheck {
    pub role: &'static str,
    pub ratio: f32,
    pub required: f32,
}

impl ContrastCheck {
    pub fn new(role: &'static str, ratio: f32, required: f32) -> Self {
        Self {
            role,
            ratio,
            required,
        }
    }

    #[inline]
    pub fn passes(&self) -> bool {
        self.ratio >= self.required
    }
}

/// Complete WCAG AA contrast validation report for a resolved theme palette.
#[derive(Clone, Debug, PartialEq)]
pub struct ThemeContrastReport {
    pub checks: Vec<ContrastCheck>,
}

impl ThemeContrastReport {
    #[inline]
    pub fn is_valid(&self) -> bool {
        self.checks.iter().all(ContrastCheck::passes)
    }

    /// Lowest WCAG contrast ratio across text roles (`required >= 4.5`).
    pub fn min_text_ratio(&self) -> f32 {
        self.checks
            .iter()
            .filter(|c| c.required >= 4.5)
            .map(|c| c.ratio)
            .fold(f32::INFINITY, f32::min)
    }

    pub fn summary(&self) -> String {
        let mut failing = self.checks.iter().filter(|check| !check.passes());
        let Some(first) = failing.next() else {
            return format!(
                "Minimum text contrast {:.1}:1 · Passes WCAG AA",
                self.min_text_ratio()
            );
        };
        let mut message = format!(
            "Low contrast: {} {:.1}:1 (needs {:.1}:1)",
            first.role, first.ratio, first.required
        );
        let extra = failing.count();
        if extra > 0 {
            message.push_str(&format!(" + {extra} more"));
        }
        message
    }
}

/// Validate a custom theme configuration against WCAG AA contrast requirements.
pub fn validate_custom_theme(
    colors: &CustomThemeColors,
    corner_radius: u8,
    density: Density,
    ui_scale: UiScale,
) -> ThemeContrastReport {
    S2Tokens::from_custom_with_radius(colors, corner_radius, density, ui_scale).validate_contrast()
}

/// Minimally adjust a custom theme's colors so all text, hover, selection, accent, and focus
/// contrast checks satisfy WCAG AA (`validate_custom_theme(...).is_valid()`).
pub fn auto_fix_custom_theme(colors: &CustomThemeColors) -> CustomThemeColors {
    let mut canvas = parse_css_color(&colors.bg_canvas).unwrap_or_else(|| hex(0x14161F));
    let mut surface = parse_css_color(&colors.bg_surface).unwrap_or_else(|| hex(0x1C1F2B));
    let mut accent = parse_css_color(&colors.accent).unwrap_or_else(|| hex(0x7C6FFF));
    let mut ink = parse_css_color(&colors.text_primary).unwrap_or_else(|| hex(0xF3F4F8));
    let mut border = parse_css_color(&colors.border).unwrap_or_else(|| hex(0x2E3347));

    let is_dark = relative_luminance(surface) < 0.42;
    let ideal_ink = if is_dark {
        hex(0xF8FAFC)
    } else {
        hex(0x111827)
    };
    let ideal_surface_target = if is_dark {
        hex(0x14161F)
    } else {
        hex(0xFFFFFF)
    };

    // Ensure surface can achieve comfortable text contrast (handles mid-gray surfaces).
    for _ in 0..16 {
        if contrast_ratio(ideal_ink, surface) >= 7.5 {
            break;
        }
        surface = mix_hsla(surface, ideal_surface_target, 0.25);
    }

    // Keep sidebar canvas in the same polarity as surface and readable under one ink ladder.
    if (relative_luminance(canvas) < 0.42) != is_dark || contrast_ratio(ideal_ink, canvas) < 7.0 {
        canvas = mix_hsla(
            surface,
            if is_dark {
                hex(0x000000)
            } else {
                hex(0x0F172A)
            },
            if is_dark { 0.22 } else { 0.05 },
        );
    }

    // Step ink toward high-contrast foreground until primary + derived muted/selection clear AA.
    for step in 0..=20 {
        let candidate = mix_hsla(ink, ideal_ink, step as f32 / 20.0);
        if contrast_ratio(candidate, surface) >= 7.5 && contrast_ratio(candidate, canvas) >= 7.5 {
            ink = candidate;
            break;
        }
        if step == 20 {
            ink = ideal_ink;
        }
    }

    // Adjust accent lightness to clear both focus/UI (>= 3.5 on surface) and on_accent (>= 4.6).
    let accent_ok = |cand: Hsla| {
        contrast_ratio(cand, surface) >= 3.5 && contrast_ratio(pick_on_accent(cand), cand) >= 4.6
    };
    if !accent_ok(accent) {
        let (h, s, orig_l) = rgb8_to_hsl(hsla_to_rgb8(accent));
        let sat = s.max(0.55);
        let mut best: Option<(f32, Hsla)> = None;
        for i in 1..=99 {
            let l = i as f32 / 100.0;
            let [r, g, b] = hsl_to_rgb8(h, sat, l);
            let cand = rgba_u8(r, g, b, 255);
            if accent_ok(cand) {
                let dist = (l - orig_l).abs();
                if best.is_none_or(|(d, _)| dist < d) {
                    best = Some((dist, cand));
                }
            }
        }
        accent = best.map(|(_, c)| c).unwrap_or_else(|| {
            if is_dark {
                hex(0x4F92FF)
            } else {
                hex(0x1473E6)
            }
        });
    }

    // Ensure border has gentle separation from surface without dominating content.
    if contrast_ratio(border, surface) < 1.18 {
        border = mix_hsla(surface, ink, if is_dark { 0.16 } else { 0.14 });
    }

    CustomThemeColors {
        bg_canvas: hsla_to_hex_upper(canvas),
        bg_surface: hsla_to_hex_upper(surface),
        accent: hsla_to_hex_upper(accent),
        text_primary: hsla_to_hex_upper(ink),
        border: hsla_to_hex_upper(border),
    }
}

/// Linearly interpolate two opaque colors in sRGB space.
#[inline]
fn mix_hsla(a: Hsla, b: Hsla, w: f32) -> Hsla {
    let ar = a.to_rgb();
    let br = b.to_rgb();
    let t = w.clamp(0.0, 1.0);
    gpui_kit::Rgba {
        r: ar.r + (br.r - ar.r) * t,
        g: ar.g + (br.g - ar.g) * t,
        b: ar.b + (br.b - ar.b) * t,
        a: 1.0,
    }
    .into()
}

/// Composite a possibly translucent `fg` over an opaque `bg` using Porter-Duff `source-over`.
#[inline]
pub fn composite_over(fg: Hsla, bg: Hsla) -> Hsla {
    let a = fg.a.clamp(0.0, 1.0);
    if a >= 0.999 {
        return fg;
    }
    let fr = fg.to_rgb();
    let br = bg.to_rgb();
    gpui_kit::Rgba {
        r: fr.r * a + br.r * (1.0 - a),
        g: fr.g * a + br.g * (1.0 - a),
        b: fr.b * a + br.b * (1.0 - a),
        a: 1.0,
    }
    .into()
}

/// Compute WCAG 2.1 contrast ratio (`1.0..=21.0`) between `fg` (composited over `bg` if translucent)
/// and opaque `bg`.
#[inline]
pub fn contrast_ratio(fg: Hsla, bg: Hsla) -> f32 {
    let resolved_fg = composite_over(fg, bg);
    let la = relative_luminance(resolved_fg);
    let lb = relative_luminance(bg);
    let (hi, lo) = if la >= lb { (la, lb) } else { (lb, la) };
    (hi + 0.05) / (lo + 0.05)
}

#[inline]
fn pick_on_accent(accent: Hsla) -> Hsla {
    let dark = hex(0x0D1017);
    let light = hex(0xFFFFFF);
    if contrast_ratio(dark, accent) >= contrast_ratio(light, accent) {
        dark
    } else {
        light
    }
}

/// Blend `surface` toward `ink` starting at `base_weight`, nudging toward `ink` when needed so
/// derived secondary/muted text preserves `target` WCAG contrast whenever `ink` itself passes.
fn adaptive_text_mix(
    surface: Hsla,
    canvas: Hsla,
    selected_bg: Hsla,
    ink: Hsla,
    base_weight: f32,
    target: f32,
) -> Hsla {
    let check_surface = contrast_ratio(ink, surface) >= target;
    let check_canvas = contrast_ratio(ink, canvas) >= target;
    let check_selected = contrast_ratio(ink, selected_bg) >= target;
    let mut w = base_weight.clamp(0.0, 1.0);
    for _ in 0..16 {
        let cand = mix_hsla(surface, ink, w);
        let ok_s = !check_surface || contrast_ratio(cand, surface) >= target;
        let ok_c = !check_canvas || contrast_ratio(cand, canvas) >= target;
        let ok_sel = !check_selected || contrast_ratio(cand, selected_bg) >= target;
        if ok_s && ok_c && ok_sel {
            return cand;
        }
        w = (w + 0.04).min(1.0);
    }
    mix_hsla(surface, ink, w)
}

/// Convert `Hsla` to uppercase `#RRGGBB` hex string.
pub fn hsla_to_hex_upper(c: Hsla) -> String {
    let [r, g, b] = hsla_to_rgb8(c);
    format!("#{r:02X}{g:02X}{b:02X}")
}

/// Compute WCAG relative luminance `[0.0, 1.0]` of an `Hsla` color.
pub fn relative_luminance(col: Hsla) -> f32 {
    fn lin(c: f32) -> f32 {
        let c = c.clamp(0.0, 1.0);
        if c <= 0.04045 {
            c / 12.92
        } else {
            ((c + 0.055) / 1.055).powf(2.4)
        }
    }
    let r = col.to_rgb();
    0.2126 * lin(r.r) + 0.7152 * lin(r.g) + 0.0722 * lin(r.b)
}

/// Parse common CSS color notations (`#rgb`, `#rrggbb`, `#rrggbbaa`, `rgb(...)`, `rgba(...)`,
/// and standard CSS named colors) used in HTML emails.
pub fn parse_css_color(raw: &str) -> Option<Hsla> {
    let trimmed = raw
        .trim()
        .trim_end_matches("!important")
        .trim()
        .to_ascii_lowercase();
    if trimmed.is_empty() || trimmed == "transparent" || trimmed == "none" || trimmed == "inherit" {
        return None;
    }

    if let Some(hex_str) = trimmed.strip_prefix('#') {
        let bytes = hex_str.as_bytes();
        return match bytes.len() {
            3 => {
                let r = u8::from_str_radix(&hex_str[0..1], 16).ok()? * 17;
                let g = u8::from_str_radix(&hex_str[1..2], 16).ok()? * 17;
                let b = u8::from_str_radix(&hex_str[2..3], 16).ok()? * 17;
                Some(rgba_u8(r, g, b, 255))
            }
            4 => {
                let r = u8::from_str_radix(&hex_str[0..1], 16).ok()? * 17;
                let g = u8::from_str_radix(&hex_str[1..2], 16).ok()? * 17;
                let b = u8::from_str_radix(&hex_str[2..3], 16).ok()? * 17;
                let a = u8::from_str_radix(&hex_str[3..4], 16).ok()? * 17;
                if a == 0 {
                    None
                } else {
                    Some(rgba_u8(r, g, b, a))
                }
            }
            6 => {
                let val = u32::from_str_radix(hex_str, 16).ok()?;
                Some(hex(val))
            }
            8 => {
                let r = u8::from_str_radix(&hex_str[0..2], 16).ok()?;
                let g = u8::from_str_radix(&hex_str[2..4], 16).ok()?;
                let b = u8::from_str_radix(&hex_str[4..6], 16).ok()?;
                let a = u8::from_str_radix(&hex_str[6..8], 16).ok()?;
                if a == 0 {
                    None
                } else {
                    Some(rgba_u8(r, g, b, a))
                }
            }
            _ => None,
        };
    }

    if let Some(inner) = trimmed
        .strip_prefix("rgba(")
        .or_else(|| trimmed.strip_prefix("rgb("))
        .and_then(|s| s.strip_suffix(')'))
    {
        let parts: Vec<&str> = inner
            .split(|c| c == ',' || c == '/' || c == ' ')
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .collect();
        if parts.len() >= 3 {
            let parse_chan = |s: &str| -> Option<u8> {
                if let Some(pct) = s.strip_suffix('%') {
                    let v = pct.parse::<f32>().ok()?;
                    Some((v.clamp(0.0, 100.0) * 2.55).round() as u8)
                } else {
                    let v = s.parse::<f32>().ok()?;
                    Some(v.clamp(0.0, 255.0).round() as u8)
                }
            };
            let r = parse_chan(parts[0])?;
            let g = parse_chan(parts[1])?;
            let b = parse_chan(parts[2])?;
            let a = if let Some(a_str) = parts.get(3) {
                if let Some(pct) = a_str.strip_suffix('%') {
                    let v = pct.parse::<f32>().ok()?.clamp(0.0, 100.0) / 100.0;
                    (v * 255.0).round() as u8
                } else {
                    let v = a_str.parse::<f32>().ok()?.clamp(0.0, 1.0);
                    (v * 255.0).round() as u8
                }
            } else {
                255
            };
            if a == 0 {
                return None;
            }
            return Some(rgba_u8(r, g, b, a));
        }
    }

    let named = match trimmed.as_str() {
        "white" => 0xFFFFFF,
        "black" => 0x000000,
        "red" => 0xFF0000,
        "green" => 0x008000,
        "blue" => 0x0000FF,
        "yellow" => 0xFFFF00,
        "orange" => 0xFFA500,
        "purple" => 0x800080,
        "pink" => 0xFFC0CB,
        "gray" | "grey" => 0x808080,
        "lightgray" | "lightgrey" => 0xD3D3D3,
        "darkgray" | "darkgrey" => 0xA9A9A9,
        "silver" => 0xC0C0C0,
        "navy" => 0x000080,
        "teal" => 0x008080,
        "cyan" | "aqua" => 0x00FFFF,
        "magenta" | "fuchsia" => 0xFF00FF,
        "lime" => 0x00FF00,
        "maroon" => 0x800000,
        "olive" => 0x808000,
        "whitesmoke" => 0xF5F5F5,
        "ghostwhite" => 0xF8F8FF,
        "aliceblue" => 0xF0F8FF,
        "ivory" => 0xFFFFF0,
        "beige" => 0xF5F5DC,
        "snow" => 0xFFFAFA,
        "gold" => 0xFFD700,
        "indigo" => 0x4B0082,
        "violet" => 0xEE82EE,
        "coral" => 0xFF7F50,
        "crimson" => 0xDC143C,
        "steelblue" => 0x4682B4,
        "royalblue" => 0x4169E1,
        "forestgreen" => 0x228B22,
        "seagreen" => 0x2E8B57,
        "slategray" | "slategrey" => 0x708090,
        "darkslategray" | "darkslategrey" => 0x2F4F4F,
        _ => return None,
    };
    Some(hex(named))
}

/// Theme colors passed from `S2Tokens` into the Blitz HTML/CSS renderer.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BlitzThemeColors {
    pub dark_ui: bool,
    pub canvas: [u8; 3],
    pub surface_elevated: [u8; 3],
    pub fg: [u8; 3],
    pub fg_muted: [u8; 3],
    pub link: [u8; 3],
    pub border: [u8; 3],
}

impl S2Tokens {
    pub fn blitz_theme(&self) -> BlitzThemeColors {
        BlitzThemeColors {
            dark_ui: self.mode == ThemeMode::Dark,
            canvas: hsla_to_rgb8(self.surface(SurfaceLayer::Layer2)),
            surface_elevated: hsla_to_rgb8(self.surface(SurfaceLayer::Elevated)),
            fg: hsla_to_rgb8(self.text_primary),
            fg_muted: hsla_to_rgb8(self.text_secondary),
            link: hsla_to_rgb8(self.accent),
            border: hsla_to_rgb8(self.border),
        }
    }
}

pub fn hsla_to_rgb8(c: Hsla) -> [u8; 3] {
    let rgba = c.to_rgb();
    [
        (rgba.r.clamp(0.0, 1.0) * 255.0).round() as u8,
        (rgba.g.clamp(0.0, 1.0) * 255.0).round() as u8,
        (rgba.b.clamp(0.0, 1.0) * 255.0).round() as u8,
    ]
}

pub fn rgb8_to_hex(c: [u8; 3]) -> String {
    format!("#{:02x}{:02x}{:02x}", c[0], c[1], c[2])
}

pub fn blend_rgb8(fg: [u8; 3], alpha: f32, bg: [u8; 3]) -> [u8; 3] {
    let a = alpha.clamp(0.0, 1.0);
    [
        (fg[0] as f32 * a + bg[0] as f32 * (1.0 - a)).round() as u8,
        (fg[1] as f32 * a + bg[1] as f32 * (1.0 - a)).round() as u8,
        (fg[2] as f32 * a + bg[2] as f32 * (1.0 - a)).round() as u8,
    ]
}

pub fn rgb8_luminance(c: [u8; 3]) -> f32 {
    let lin = |v: u8| {
        let s = v as f32 / 255.0;
        if s <= 0.03928 {
            s / 12.92
        } else {
            ((s + 0.055) / 1.055).powf(2.4)
        }
    };
    0.2126 * lin(c[0]) + 0.7152 * lin(c[1]) + 0.0722 * lin(c[2])
}

pub fn rgb8_contrast(a: [u8; 3], b: [u8; 3]) -> f32 {
    let la = rgb8_luminance(a);
    let lb = rgb8_luminance(b);
    let (hi, lo) = if la > lb { (la, lb) } else { (lb, la) };
    (hi + 0.05) / (lo + 0.05)
}

pub fn adapt_accent_ink_for_dark(c: [u8; 3], theme: BlitzThemeColors) -> [u8; 3] {
    let (h, s, l) = rgb8_to_hsl(c);
    if s > 0.35 {
        hsl_to_rgb8(h, s.min(0.85), 0.72)
    } else if l > 0.35 {
        theme.fg_muted
    } else {
        theme.fg
    }
}

fn rgb8_to_hsl(c: [u8; 3]) -> (f32, f32, f32) {
    let r = c[0] as f32 / 255.0;
    let g = c[1] as f32 / 255.0;
    let b = c[2] as f32 / 255.0;
    let max = r.max(g).max(b);
    let min = r.min(g).min(b);
    let l = (max + min) * 0.5;
    if (max - min).abs() < 1e-6 {
        return (0.0, 0.0, l);
    }
    let d = max - min;
    let s = if l > 0.5 {
        d / (2.0 - max - min)
    } else {
        d / (max + min)
    };
    let h = if (max - r).abs() < 1e-6 {
        ((g - b) / d + if g < b { 6.0 } else { 0.0 }) / 6.0
    } else if (max - g).abs() < 1e-6 {
        ((b - r) / d + 2.0) / 6.0
    } else {
        ((r - g) / d + 4.0) / 6.0
    };
    (h, s, l)
}

fn hsl_to_rgb8(h: f32, s: f32, l: f32) -> [u8; 3] {
    if s <= 1e-6 {
        let v = (l.clamp(0.0, 1.0) * 255.0).round() as u8;
        return [v, v, v];
    }
    let q = if l < 0.5 {
        l * (1.0 + s)
    } else {
        l + s - l * s
    };
    let p = 2.0 * l - q;
    let ch = |mut t: f32| {
        if t < 0.0 {
            t += 1.0;
        }
        if t > 1.0 {
            t -= 1.0;
        }
        if t < 1.0 / 6.0 {
            p + (q - p) * 6.0 * t
        } else if t < 0.5 {
            q
        } else if t < 2.0 / 3.0 {
            p + (q - p) * (2.0 / 3.0 - t) * 6.0
        } else {
            p
        }
    };
    [
        (ch(h + 1.0 / 3.0).clamp(0.0, 1.0) * 255.0).round() as u8,
        (ch(h).clamp(0.0, 1.0) * 255.0).round() as u8,
        (ch(h - 1.0 / 3.0).clamp(0.0, 1.0) * 255.0).round() as u8,
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shape_scale_matches_defaults_and_scales_monotonically() {
        let def = S2Tokens::for_mode(ThemeMode::Light);
        assert_eq!(
            (
                def.radius_sm(),
                def.radius_md(),
                def.radius_container(),
                def.radius_card()
            ),
            (RADIUS_SM, RADIUS_MD, RADIUS_CONTAINER, RADIUS_CARD)
        );
        let sharp = S2Tokens::from_custom_with_radius(
            &CustomThemeColors::default(),
            0,
            Density::Comfortable,
            UiScale::Default,
        );
        assert_eq!(
            (
                sharp.radius_sm(),
                sharp.radius_md(),
                sharp.radius_container(),
                sharp.radius_card()
            ),
            (0.0, 0.0, 0.0, 0.0)
        );
        let soft = S2Tokens::from_custom_with_radius(
            &CustomThemeColors::default(),
            20,
            Density::Comfortable,
            UiScale::Default,
        );
        assert!(
            soft.radius_sm() < soft.radius_md()
                && soft.radius_md() <= soft.radius_container()
                && soft.radius_container() <= soft.radius_card()
        );
    }

    #[test]
    fn gpui_theme_sync_invalidates_on_every_single_token_change() {
        let base_c = CustomThemeColors::default();
        let make = |c: &CustomThemeColors, r: u8, s: UiScale| {
            S2Tokens::from_custom_with_radius(c, r, Density::Comfortable, s)
        };
        let base = make(&base_c, DEFAULT_CORNER_RADIUS, UiScale::Default);
        let mut theme = Theme::default();
        base.apply_to_gpui_theme(&mut theme);
        assert!(!base.gpui_theme_needs_sync(&theme));

        for (label, mutate) in [
            (
                "text-only",
                (|c: &mut CustomThemeColors| c.text_primary = "#E2E8F0".into())
                    as fn(&mut CustomThemeColors),
            ),
            ("border-only", |c: &mut CustomThemeColors| {
                c.border = "#475569".into()
            }),
            ("accent-only", |c: &mut CustomThemeColors| {
                c.accent = "#10B981".into()
            }),
            ("canvas-only", |c: &mut CustomThemeColors| {
                c.bg_canvas = "#0F121A".into()
            }),
            ("surface-only", |c: &mut CustomThemeColors| {
                c.bg_surface = "#202432".into()
            }),
        ] {
            let mut next = base_c.clone();
            mutate(&mut next);
            assert!(
                make(&next, DEFAULT_CORNER_RADIUS, UiScale::Default).gpui_theme_needs_sync(&theme),
                "{label} change must invalidate GPUI Theme"
            );
        }

        let r16 = make(&base_c, 16, UiScale::Default);
        assert!(r16.gpui_theme_needs_sync(&theme));
        r16.apply_to_gpui_theme(&mut theme);
        assert_eq!((theme.radius, theme.radius_lg), (px(16.0), px(24.0)));
        assert!(!r16.gpui_theme_needs_sync(&theme));
        assert!(make(&base_c, 16, UiScale::Large).gpui_theme_needs_sync(&theme));
    }

    #[test]
    fn contrast_validation_accepts_presets_rejects_unreadable_and_auto_fixes() {
        for preset in ThemePreset::ALL {
            for mode in [ThemeMode::Light, ThemeMode::Dark] {
                let r = S2Tokens::for_preset(mode, preset, Density::Comfortable, UiScale::Default)
                    .validate_contrast();
                assert!(r.is_valid(), "{preset:?}/{mode:?}: {}", r.summary());
            }
        }
        assert!(
            validate_custom_theme(
                &CustomThemeColors::default(),
                DEFAULT_CORNER_RADIUS,
                Density::Comfortable,
                UiScale::Default
            )
            .is_valid()
        );

        let broken = CustomThemeColors {
            bg_canvas: "#FFFFFF".into(),
            bg_surface: "#222222".into(),
            accent: "#282828".into(),
            text_primary: "#444444".into(),
            border: "#222222".into(),
        };
        assert!(
            !validate_custom_theme(
                &broken,
                DEFAULT_CORNER_RADIUS,
                Density::Comfortable,
                UiScale::Default
            )
            .is_valid()
        );
        let fixed = auto_fix_custom_theme(&broken);
        let report = validate_custom_theme(
            &fixed,
            DEFAULT_CORNER_RADIUS,
            Density::Comfortable,
            UiScale::Default,
        );
        assert!(report.is_valid(), "{} ({fixed:?})", report.summary());
    }
}
