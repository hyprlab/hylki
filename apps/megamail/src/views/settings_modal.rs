//! Spectrum 2 Settings modal (`Elevated`) with General (Theme, Density, Scale, Layout,
//! Reader, Privacy, Shortcuts), Spark-style per-account Signatures (including custom HTML
//! footers), and Reusable Email Body Templates — backed by shared [`dialog_shell`],
//! [`SignatureForm`], [`TemplateForm`], and [`STATIC_COMMANDS`].

use gpui_kit::assets::IconName;
use gpui_kit::component::Sizable as _;
use gpui_kit::component::color_picker::{ColorPickerEvent, ColorPickerState, ColorSelect};
use gpui_kit::component::input::{Input, InputState};
use gpui_kit::component::slider::{Slider, SliderEvent, SliderState};
use gpui_kit::component::spinner::Spinner;
use gpui_kit::component::switch::Switch;
use gpui_kit::component::tab::{Tab, TabBar};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    App, AppContext as _, Context, Div, Entity, EventEmitter, FocusHandle, Focusable, Hsla,
    InteractiveElement as _, IntoElement, KeyDownEvent, ParentElement as _, Render,
    StatefulInteractiveElement as _, Styled as _, Subscription, Window, div, px,
};

use crate::store::preferences::ThemeEdit;
use crate::store::{
    AutoRule, AutoRuleAction, CustomThemeColors, DEFAULT_CORNER_RADIUS, Density, LayoutMode,
    MAX_CORNER_RADIUS, MIN_CORNER_RADIUS, MailStore, ReaderMode, ThemePreset, UiScale,
};
use crate::ui::atoms::{
    DialogAlign, DialogBodyMode, DialogConfig, DialogHeight, account_default_row, action_btn,
    dialog_shell, hairline_h, input_shell, kbd_hint, kit_btn, library_item_card, pill_tag,
    row_bond, row_peer, section_header, setting_row,
};
use crate::ui::icons;
use crate::ui::motion;
use crate::ui::tokens::{
    ButtonTone, RADIUS_PILL, S2Tokens, SP_4, SP_6, SP_8, SP_12, SP_16, SurfaceLayer, TYPE_BODY_S,
    TYPE_DETAIL, TYPE_TITLE_M, TYPE_TITLE_S, WEIGHT_BOLD, WEIGHT_MEDIUM, auto_fix_custom_theme,
    hsla_to_hex_upper, parse_css_color,
};
use crate::views::signature_editor::{SignatureForm, TemplateForm, signature_subtitle};
use crate::views::{
    Escape, KEYBIND_SPECS, bind_shortcuts, display_keystroke, format_keystroke_for_binding,
};

/// Events emitted by [`SettingsModal`].
#[derive(Clone, Debug)]
pub enum SettingsEvent {
    Close,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum SettingsTab {
    General,
    Signatures,
    Templates,
    Keybinds,
    Rules,
}

impl SettingsTab {
    fn index(self) -> usize {
        match self {
            SettingsTab::General => 0,
            SettingsTab::Signatures => 1,
            SettingsTab::Templates => 2,
            SettingsTab::Keybinds => 3,
            SettingsTab::Rules => 4,
        }
    }

    fn from_index(i: usize) -> Self {
        match i {
            1 => SettingsTab::Signatures,
            2 => SettingsTab::Templates,
            3 => SettingsTab::Keybinds,
            4 => SettingsTab::Rules,
            _ => SettingsTab::General,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum RuleActionChoice {
    Trash,
    Archive,
    StripGmailImportant,
    CopyLabel,
}

impl RuleActionChoice {
    fn label(self) -> &'static str {
        match self {
            Self::Trash => "Auto-Trash",
            Self::Archive => "Auto-Archive",
            Self::StripGmailImportant => "Strip Important",
            Self::CopyLabel => "Apply Label",
        }
    }
}

/// Curated starter palettes for the Custom Theme Studio.
const CUSTOM_THEME_STARTERS: [(&str, &str, &str, &str, &str, &str); 4] = [
    (
        "Matari Obsidian",
        "#111218",
        "#191B24",
        "#7C6FFF",
        "#F4F5FA",
        "#2A2E3F",
    ),
    (
        "Studio Amber",
        "#161311",
        "#201B18",
        "#F59E0B",
        "#FAF4EC",
        "#382F29",
    ),
    (
        "Emerald Console",
        "#0D1614",
        "#13201D",
        "#10B981",
        "#ECFDF5",
        "#243A34",
    ),
    (
        "Nordic Paper",
        "#F2F4F8",
        "#FFFFFF",
        "#2563EB",
        "#111827",
        "#D5DCE6",
    ),
];

/// Featured swatches displayed inside GPUI Kit's native ColorSelect popover.
fn studio_featured_colors() -> Vec<Hsla> {
    [
        "#7C6FFF", "#3B82F6", "#10B981", "#F59E0B", "#EC4899", "#EF4444", "#06B6D4", "#8B5CF6",
        "#111218", "#191B24", "#0D1614", "#161311", "#F2F4F8", "#FFFFFF", "#2A2E3F", "#D5DCE6",
    ]
    .into_iter()
    .filter_map(parse_css_color)
    .collect()
}

fn color_or_fallback(hex: &str, fallback_hex: &str) -> Hsla {
    parse_css_color(hex)
        .or_else(|| parse_css_color(fallback_hex))
        .unwrap_or_else(gpui_kit::black)
}

fn swatch_dots(tokens: &S2Tokens, c1: Hsla, c2: Hsla, c3: Hsla) -> Div {
    row_bond(tokens)
        .flex_shrink_0()
        .children([c1, c2, c3].map(|color| {
            div()
                .size(px(14.0))
                .rounded(px(RADIUS_PILL))
                .bg(color)
                .border_1()
                .border_color(tokens.border_strong)
        }))
}

pub struct SettingsModal {
    focus_handle: FocusHandle,
    store: Entity<MailStore>,
    tab: SettingsTab,
    sig_form: SignatureForm,
    tpl_form: TemplateForm,
    theme_canvas_picker: Entity<ColorPickerState>,
    theme_surface_picker: Entity<ColorPickerState>,
    theme_accent_picker: Entity<ColorPickerState>,
    theme_text_picker: Entity<ColorPickerState>,
    theme_border_picker: Entity<ColorPickerState>,
    theme_name_input: Entity<InputState>,
    corner_radius_slider: Entity<SliderState>,
    feedback: Option<(bool, String)>,
    recording_keybind_id: Option<&'static str>,
    show_new_rule: bool,
    rule_name_input: Entity<InputState>,
    rule_patterns_input: Entity<InputState>,
    rule_label_input: Entity<InputState>,
    rule_action_choice: RuleActionChoice,
    _obs: Subscription,
    _picker_subs: Vec<Subscription>,
}

impl EventEmitter<SettingsEvent> for SettingsModal {}

impl SettingsModal {
    pub fn new(store: Entity<MailStore>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let focus_handle = cx.focus_handle();
        window.focus(&focus_handle, cx);
        let obs = cx.observe(&store, |_, _, cx| cx.notify());
        let sig_form = SignatureForm::new(window, cx);
        let tpl_form = TemplateForm::new(window, cx);
        let (ct, init_radius) = {
            let p = store.read(cx).prefs();
            (p.custom_theme.clone(), p.corner_radius)
        };
        let def = CustomThemeColors::default();
        let mut make_picker = |raw: &str, fb: &str, cx: &mut Context<Self>| {
            let col = color_or_fallback(raw, fb);
            cx.new(|cx| ColorPickerState::new(window, cx).default_value(col))
        };
        let theme_canvas_picker = make_picker(&ct.bg_canvas, &def.bg_canvas, cx);
        let theme_surface_picker = make_picker(&ct.bg_surface, &def.bg_surface, cx);
        let theme_accent_picker = make_picker(&ct.accent, &def.accent, cx);
        let theme_text_picker = make_picker(&ct.text_primary, &def.text_primary, cx);
        let theme_border_picker = make_picker(&ct.border, &def.border, cx);
        let theme_name_input =
            cx.new(|cx| InputState::new(window, cx).placeholder("Theme name (e.g. Night Studio)"));
        let corner_radius_slider = cx.new(|_| {
            SliderState::new()
                .min(f32::from(MIN_CORNER_RADIUS))
                .max(f32::from(MAX_CORNER_RADIUS))
                .step(1.0)
                .default_value(f32::from(init_radius))
        });
        let mut _picker_subs: Vec<Subscription> = [
            &theme_canvas_picker,
            &theme_surface_picker,
            &theme_accent_picker,
            &theme_text_picker,
            &theme_border_picker,
        ]
        .into_iter()
        .map(|picker| {
            cx.subscribe(picker, |this, _, ev: &ColorPickerEvent, cx| {
                let ColorPickerEvent::Change(Some(_)) = ev else {
                    return;
                };
                let colors = this.picker_colors(cx);
                this.edit_theme(ThemeEdit::Custom(colors, this.radius(cx)), cx);
            })
        })
        .collect();
        _picker_subs.push(
            cx.subscribe(&corner_radius_slider, |this, _, ev: &SliderEvent, cx| {
                if let SliderEvent::Release(val) = ev {
                    this.edit_theme(ThemeEdit::Radius(val.end().round() as u8), cx);
                } else {
                    cx.notify();
                }
            }),
        );
        let rule_name_input =
            cx.new(|cx| InputState::new(window, cx).placeholder("Rule name (e.g. Mute CI Bots)"));
        let rule_patterns_input = cx.new(|cx| {
            InputState::new(window, cx).placeholder(
                "Comma-separated sender domains or names (e.g. bot@ci.io, newsletter@)",
            )
        });
        let rule_label_input =
            cx.new(|cx| InputState::new(window, cx).placeholder("IMAP label (e.g. Finance)"));

        Self {
            focus_handle,
            store,
            tab: SettingsTab::General,
            sig_form,
            tpl_form,
            theme_canvas_picker,
            theme_surface_picker,
            theme_accent_picker,
            theme_text_picker,
            theme_border_picker,
            theme_name_input,
            corner_radius_slider,
            feedback: None,
            recording_keybind_id: None,
            show_new_rule: false,
            rule_name_input,
            rule_patterns_input,
            rule_label_input,
            rule_action_choice: RuleActionChoice::Trash,
            _obs: obs,
            _picker_subs,
        }
    }

    fn save_change(
        &mut self,
        cx: &mut Context<Self>,
        edit: impl FnOnce(&mut MailStore) -> Result<(), String>,
    ) -> bool {
        let result = self.store.update(cx, |store, cx| {
            edit(store)?;
            cx.notify();
            Ok(())
        });
        self.feedback = result.err().map(|error| (true, error));
        cx.notify();
        self.feedback.is_none()
    }

    fn edit_theme(&mut self, edit: ThemeEdit<'_>, cx: &mut Context<Self>) -> bool {
        self.save_change(cx, |store| store.edit_theme(edit))
    }

    fn radius(&self, cx: &App) -> u8 {
        self.corner_radius_slider.read(cx).value().end().round() as u8
    }

    fn picker_colors(&self, cx: &App) -> CustomThemeColors {
        let cur = self.store.read(cx).prefs().custom_theme.clone();
        let pick = |p: &Entity<ColorPickerState>, fb: String| {
            p.read(cx).value().map(hsla_to_hex_upper).unwrap_or(fb)
        };
        CustomThemeColors {
            bg_canvas: pick(&self.theme_canvas_picker, cur.bg_canvas),
            bg_surface: pick(&self.theme_surface_picker, cur.bg_surface),
            accent: pick(&self.theme_accent_picker, cur.accent),
            text_primary: pick(&self.theme_text_picker, cur.text_primary),
            border: pick(&self.theme_border_picker, cur.border),
        }
    }

    fn set_palette(
        &mut self,
        colors: CustomThemeColors,
        radius: u8,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.edit_theme(ThemeEdit::Custom(colors.clone(), radius), cx) {
            self.load_custom_theme_pickers(&colors, window, cx);
            self.sync_radius_slider(radius, window, cx);
        }
    }

    fn apply_saved_theme(&mut self, id: &str, window: &mut Window, cx: &mut Context<Self>) {
        if !self.edit_theme(ThemeEdit::Apply(id), cx) {
            return;
        }
        let prefs = self.store.read(cx).prefs();
        let colors = prefs.custom_theme.clone();
        let radius = prefs.corner_radius;
        let name = prefs
            .saved_themes
            .iter()
            .find(|t| t.id == id)
            .map(|t| t.name.clone());
        self.load_custom_theme_pickers(&colors, window, cx);
        self.sync_radius_slider(radius, window, cx);
        if let Some(name) = name {
            self.theme_name_input
                .update(cx, |i, cx| i.set_value(name, window, cx));
        }
    }

    fn load_custom_theme_pickers(
        &mut self,
        colors: &CustomThemeColors,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let def = CustomThemeColors::default();
        for (picker, raw, fb) in [
            (&self.theme_canvas_picker, &colors.bg_canvas, &def.bg_canvas),
            (
                &self.theme_surface_picker,
                &colors.bg_surface,
                &def.bg_surface,
            ),
            (&self.theme_accent_picker, &colors.accent, &def.accent),
            (
                &self.theme_text_picker,
                &colors.text_primary,
                &def.text_primary,
            ),
            (&self.theme_border_picker, &colors.border, &def.border),
        ] {
            let col = color_or_fallback(raw, fb);
            picker.update(cx, |p, cx| p.set_value(col, window, cx));
        }
    }

    fn sync_radius_slider(&mut self, radius: u8, window: &mut Window, cx: &mut Context<Self>) {
        self.corner_radius_slider
            .update(cx, |s, cx| s.set_value(f32::from(radius), window, cx));
    }

    fn on_key_down(&mut self, ev: &KeyDownEvent, _window: &mut Window, cx: &mut Context<Self>) {
        if let Some(cmd_id) = self.recording_keybind_id {
            cx.stop_propagation();
            if ev.keystroke.key == "escape" {
                self.recording_keybind_id = None;
                cx.notify();
                return;
            }
            if let Some(binding) = format_keystroke_for_binding(&ev.keystroke) {
                self.recording_keybind_id = None;
                let updated_prefs = self.store.update(cx, |s, cx| {
                    s.set_custom_keybind(cmd_id, Some(binding));
                    let p = s.prefs().clone();
                    cx.notify();
                    p
                });
                bind_shortcuts(cx, &updated_prefs);
                cx.notify();
            }
            return;
        }
        if ev.keystroke.key == "escape" {
            cx.stop_propagation();
            cx.emit(SettingsEvent::Close);
        }
    }
}

impl Focusable for SettingsModal {
    fn focus_handle(&self, _cx: &App) -> FocusHandle {
        self.focus_handle.clone()
    }
}

fn segmented_pills<T: Copy + PartialEq + 'static>(
    id_prefix: &'static str,
    _tokens: &S2Tokens,
    current: T,
    options: &[(&'static str, T)],
    on_pick: impl Fn(T, &mut App) + Clone + 'static,
) -> TabBar {
    let selected = options
        .iter()
        .position(|(_, val)| *val == current)
        .unwrap_or(0);
    let values: Vec<T> = options.iter().map(|(_, v)| *v).collect();
    TabBar::new(id_prefix)
        .segmented()
        .small()
        .selected_index(selected)
        .children(options.iter().map(|&(label, _)| Tab::new().label(label)))
        .on_click(move |idx, _, cx| {
            if let Some(&val) = values.get(*idx) {
                on_pick(val, cx);
            }
        })
}

fn library_header(
    tokens: &S2Tokens,
    title: &str,
    btn_id: &'static str,
    btn_label: &str,
    btn_tooltip: &str,
    on_new: impl Fn(&mut Window, &mut App) + 'static,
) -> Div {
    div()
        .w_full()
        .flex()
        .flex_row()
        .items_center()
        .justify_between()
        .flex_wrap()
        .gap(px(SP_6))
        .child(section_header(tokens, title))
        .child(
            kit_btn(
                btn_id,
                ButtonTone::Accent,
                Some(IconName::SquarePen),
                Some(btn_label),
                Some(btn_tooltip),
            )
            .xsmall()
            .on_click(move |_, window, cx| on_new(window, cx)),
        )
}

#[allow(clippy::too_many_arguments)]
fn inline_editor_card(
    tokens: &S2Tokens,
    title: &str,
    header_controls: impl IntoElement,
    fields: impl IntoElement,
    footer_left: Option<gpui_kit::AnyElement>,
    cancel_id: &'static str,
    save_id: &'static str,
    save_label: &str,
    on_cancel: impl Fn(&mut Window, &mut App) + 'static,
    on_save: impl Fn(&mut Window, &mut App) + 'static,
) -> Div {
    let actions = row_bond(tokens)
        .child(
            kit_btn(cancel_id, ButtonTone::Quiet, None, Some("Cancel"), None)
                .xsmall()
                .on_click(move |_, window, cx| on_cancel(window, cx)),
        )
        .child(
            kit_btn(
                save_id,
                ButtonTone::Accent,
                Some(IconName::Check),
                Some(save_label),
                None,
            )
            .xsmall()
            .on_click(move |_, window, cx| on_save(window, cx)),
        );

    div()
        .w_full()
        .p(px(SP_12))
        .rounded(px(tokens.radius_md()))
        .bg(tokens.surface(SurfaceLayer::Layer1))
        .border_1()
        .border_color(tokens.accent)
        .flex()
        .flex_col()
        .gap(px(SP_8))
        .child(
            div()
                .w_full()
                .flex()
                .flex_row()
                .flex_wrap()
                .items_center()
                .justify_between()
                .gap(px(SP_6))
                .child(
                    div()
                        .text_size(px(tokens.text(TYPE_TITLE_S)))
                        .font_weight(WEIGHT_BOLD)
                        .text_color(tokens.text_primary)
                        .child(title.to_owned()),
                )
                .child(header_controls),
        )
        .child(fields)
        .child(
            div()
                .w_full()
                .flex()
                .flex_row()
                .flex_wrap()
                .items_center()
                .when(footer_left.is_some(), |el| el.justify_between())
                .when(footer_left.is_none(), |el| el.justify_end())
                .gap(px(SP_6))
                .when_some(footer_left, |el, left| el.child(left))
                .child(actions),
        )
}

impl Render for SettingsModal {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let store_r = self.store.read(cx);
        let prefs = store_r.prefs().clone();
        let accounts = store_r.accounts().to_vec();
        let signatures = store_r.signatures().to_vec();
        let snippets = store_r.snippets().to_vec();
        let rules = store_r.rules().to_vec();
        let organizing = store_r.is_organizing();
        let acct_sig_defaults: Vec<(String, Option<String>)> = accounts
            .iter()
            .map(|a| {
                (
                    a.id.clone(),
                    store_r.default_signature_for(&a.id).map(|s| s.id.clone()),
                )
            })
            .collect();
        let acct_tpl_defaults: Vec<(String, Option<String>)> = accounts
            .iter()
            .map(|a| {
                (
                    a.id.clone(),
                    store_r.default_snippet_for(&a.id).map(|s| s.id.clone()),
                )
            })
            .collect();
        let _ = store_r;

        let mut tokens = S2Tokens::from_prefs(window, &prefs);
        // Preview while dragging. Only the release writes preferences.
        tokens.corner_radius = f32::from(self.radius(cx));
        let store_handle = self.store.clone();
        let modal = cx.entity();
        let reduced = motion::prefers_reduced(prefs.reduced_motion, cx);
        let active_tab = self.tab;

        let tab_body = match active_tab {
            SettingsTab::General => {
                let radius = self.radius(cx);
                let mut theme_cards = div()
                    .w_full()
                    .py(px(SP_6))
                    .flex()
                    .flex_row()
                    .flex_wrap()
                    .gap(px(SP_8));
                for preset in ThemePreset::ALL {
                    let active = prefs.theme_preset == preset;
                    let (l1, l2, acc) =
                        S2Tokens::preset_swatch_for(tokens.mode, preset, &prefs.custom_theme);
                    let sh = modal.clone();
                    let hover_bg = tokens.hover_bg;
                    theme_cards = theme_cards.child(
                        div()
                            .id(("settings-preset", preset as usize))
                            .flex_1()
                            .min_w(px(130.0))
                            .p(px(SP_8))
                            .rounded(px(tokens.radius_md()))
                            .border_1()
                            .border_color(if active { tokens.accent } else { tokens.border })
                            .bg(if active {
                                tokens.selected_bg
                            } else {
                                tokens.surface(SurfaceLayer::Layer1)
                            })
                            .cursor_pointer()
                            .hover(move |s| s.bg(hover_bg))
                            .on_click(move |_, _, cx| {
                                sh.update(cx, |this, cx| {
                                    this.edit_theme(ThemeEdit::Preset(preset), cx);
                                });
                            })
                            .flex()
                            .flex_col()
                            .gap(px(SP_6))
                            .child(
                                div()
                                    .w_full()
                                    .flex()
                                    .flex_row()
                                    .items_center()
                                    .justify_between()
                                    .child(swatch_dots(&tokens, l1, l2, acc))
                                    .when(active, |el| {
                                        el.child(icons::icon(IconName::Check, 13.0, tokens.accent))
                                    }),
                            )
                            .child(
                                div()
                                    .flex()
                                    .flex_col()
                                    .gap(px(1.0))
                                    .child(
                                        div()
                                            .text_size(px(tokens.text(TYPE_BODY_S)))
                                            .font_weight(WEIGHT_BOLD)
                                            .text_color(tokens.text_primary)
                                            .child(preset.label()),
                                    )
                                    .child(
                                        div()
                                            .text_size(px(tokens.text(TYPE_DETAIL)))
                                            .text_color(tokens.text_muted)
                                            .child(preset.subtitle()),
                                    ),
                            ),
                    );
                }

                let sh_mode = modal.clone();
                let appearance_control = segmented_pills(
                    "settings-theme",
                    &tokens,
                    prefs.dark_mode,
                    &[
                        ("System", None),
                        ("Light", Some(false)),
                        ("Dark", Some(true)),
                    ],
                    move |target, cx| {
                        sh_mode.update(cx, |this, cx| {
                            this.edit_theme(ThemeEdit::Mode(target), cx);
                        });
                    },
                );
                let sh_den = modal.clone();
                let density_control = segmented_pills(
                    "settings-density",
                    &tokens,
                    prefs.density,
                    &[
                        (Density::Compact.label(), Density::Compact),
                        (Density::Comfortable.label(), Density::Comfortable),
                        (Density::Spacious.label(), Density::Spacious),
                    ],
                    move |d, cx| {
                        sh_den.update(cx, |this, cx| {
                            this.edit_theme(ThemeEdit::Density(d), cx);
                        });
                    },
                );
                let sh_sc = modal.clone();
                let scale_control = segmented_pills(
                    "settings-scale",
                    &tokens,
                    prefs.ui_scale,
                    &[
                        (UiScale::Small.short_label(), UiScale::Small),
                        (UiScale::Default.short_label(), UiScale::Default),
                        (UiScale::Large.short_label(), UiScale::Large),
                    ],
                    move |sc, cx| {
                        sh_sc.update(cx, |this, cx| {
                            this.edit_theme(ThemeEdit::Scale(sc), cx);
                        });
                    },
                );
                let sh_lay = store_handle.clone();
                let layout_control = segmented_pills(
                    "settings-layout",
                    &tokens,
                    prefs.layout,
                    &[
                        (LayoutMode::Full.label(), LayoutMode::Full),
                        (LayoutMode::Right.label(), LayoutMode::Right),
                        (LayoutMode::Below.label(), LayoutMode::Below),
                    ],
                    move |m, cx| {
                        sh_lay.update(cx, |s, cx| {
                            s.set_layout(m);
                            cx.notify();
                        });
                    },
                );
                let sh_rdr = store_handle.clone();
                let reader_control = segmented_pills(
                    "settings-reader",
                    &tokens,
                    prefs.reader_mode,
                    &[
                        (ReaderMode::Original.label(), ReaderMode::Original),
                        (ReaderMode::Clean.label(), ReaderMode::Clean),
                        (ReaderMode::Text.label(), ReaderMode::Text),
                    ],
                    move |m, cx| {
                        sh_rdr.update(cx, |s, cx| {
                            s.set_reader_mode(m);
                            cx.notify();
                        });
                    },
                );

                let m_rst_r = modal.clone();
                let radius_control = row_peer(&tokens)
                    .flex_wrap()
                    .child(
                        div().w(px(140.0)).child(
                            Slider::new(&self.corner_radius_slider)
                                .accessibility_label("Corner radius"),
                        ),
                    )
                    .child(
                        div()
                            .min_w(px(36.0))
                            .text_size(px(tokens.text(TYPE_DETAIL)))
                            .font_weight(WEIGHT_MEDIUM)
                            .text_color(tokens.text_secondary)
                            .child(format!("{radius} px")),
                    )
                    .when(radius != DEFAULT_CORNER_RADIUS, |el| {
                        el.child(
                            kit_btn(
                                "settings-radius-reset",
                                ButtonTone::Quiet,
                                None,
                                Some("Reset"),
                                Some("Reset corner radius to 8 px"),
                            )
                            .xsmall()
                            .on_click(move |_, window, cx| {
                                m_rst_r.update(cx, |this, cx| {
                                    if this.edit_theme(ThemeEdit::Radius(DEFAULT_CORNER_RADIUS), cx)
                                    {
                                        this.sync_radius_slider(DEFAULT_CORNER_RADIUS, window, cx);
                                    }
                                });
                            }),
                        )
                    });

                let sh_img = store_handle.clone();
                let sh_pnl = store_handle.clone();
                let sh_mot = store_handle.clone();

                let m_customize = modal.clone();
                let preset_colors_seed = tokens.to_custom_colors();
                let theme_header = div()
                    .flex_wrap()
                    .gap(px(SP_6))
                    .w_full()
                    .flex()
                    .flex_row()
                    .items_center()
                    .justify_between()
                    .child(section_header(&tokens, "Theme & Palette"))
                    .when(prefs.theme_preset != ThemePreset::Custom, |el| {
                        el.child(
                            kit_btn(
                                "settings-theme-customize",
                                ButtonTone::Secondary,
                                Some(IconName::Palette),
                                Some("Customize"),
                                Some("Copy this palette into Custom"),
                            )
                            .xsmall()
                            .on_click(move |_, window, cx| {
                                m_customize.update(cx, |this, cx| {
                                    this.set_palette(
                                        preset_colors_seed.clone(),
                                        radius,
                                        window,
                                        cx,
                                    );
                                });
                            }),
                        )
                    });

                let m_reset_theme = modal.clone();
                let m_fix_contrast = modal.clone();
                let m_save_theme = modal.clone();
                let custom_theme_panel = (prefs.theme_preset == ThemePreset::Custom).then(|| {
                    let featured = studio_featured_colors();
                    let current_custom = self.picker_colors(cx);
                    let contrast = crate::ui::tokens::validate_custom_theme(
                        &current_custom,
                        radius,
                        prefs.density,
                        prefs.ui_scale,
                    );
                    let contrast_ok = contrast.is_valid();
                    let contrast_summary = contrast.summary();

                    let mut starters = div().w_full().flex().flex_row().flex_wrap().gap(px(SP_6));
                    for (idx, &(label, c, s, a, t_col, b)) in
                        CUSTOM_THEME_STARTERS.iter().enumerate()
                    {
                        let m_st = modal.clone();
                        starters = starters.child(
                            kit_btn(
                                ("custom-theme-starter", idx),
                                ButtonTone::Secondary,
                                Some(IconName::Palette),
                                Some(label),
                                Some("Load starter palette"),
                            )
                            .xsmall()
                            .on_click(move |_, window, cx| {
                                let colors = CustomThemeColors {
                                    bg_canvas: c.to_owned(),
                                    bg_surface: s.to_owned(),
                                    accent: a.to_owned(),
                                    text_primary: t_col.to_owned(),
                                    border: b.to_owned(),
                                };
                                m_st.update(cx, |this, cx| {
                                    this.set_palette(colors, radius, window, cx);
                                });
                            }),
                        );
                    }

                    let pickers: [(&str, &Entity<ColorPickerState>); 5] = [
                        ("Canvas", &self.theme_canvas_picker),
                        ("Surface", &self.theme_surface_picker),
                        ("Accent", &self.theme_accent_picker),
                        ("Text", &self.theme_text_picker),
                        ("Border", &self.theme_border_picker),
                    ];
                    let mut picker_grid =
                        div().w_full().flex().flex_row().flex_wrap().gap(px(SP_8));
                    for (label, picker) in pickers {
                        picker_grid = picker_grid.child(
                            div()
                                .flex_1()
                                .min_w(px(138.0))
                                .flex()
                                .flex_col()
                                .gap(px(4.0))
                                .child(
                                    div()
                                        .text_size(px(tokens.text(TYPE_DETAIL)))
                                        .font_weight(WEIGHT_MEDIUM)
                                        .text_color(tokens.text_secondary)
                                        .child(label),
                                )
                                .child(
                                    ColorSelect::new(picker)
                                        .small()
                                        .featured_colors(featured.clone())
                                        .accessibility_label(format!("{label} color")),
                                ),
                        );
                    }

                    let contrast_bar = div()
                        .w_full()
                        .px(px(SP_8))
                        .py(px(SP_6))
                        .rounded(px(tokens.radius_md()))
                        .bg(if contrast_ok {
                            tokens.positive_soft
                        } else {
                            tokens.negative_soft
                        })
                        .border_1()
                        .border_color(if contrast_ok {
                            tokens.positive
                        } else {
                            tokens.negative
                        })
                        .flex()
                        .flex_row()
                        .flex_wrap()
                        .items_center()
                        .justify_between()
                        .gap(px(SP_8))
                        .child(
                            row_bond(&tokens)
                                .max_w_full()
                                .min_w_0()
                                .child(icons::icon(
                                    if contrast_ok {
                                        IconName::ShieldCheck
                                    } else {
                                        IconName::TriangleAlert
                                    },
                                    14.0,
                                    if contrast_ok {
                                        tokens.positive
                                    } else {
                                        tokens.negative
                                    },
                                ))
                                .child(
                                    div()
                                        .text_size(px(tokens.text(TYPE_DETAIL)))
                                        .font_weight(WEIGHT_MEDIUM)
                                        .text_color(tokens.text_primary)
                                        .child(contrast_summary),
                                ),
                        )
                        .when(!contrast_ok, |el| {
                            el.child(
                                kit_btn(
                                    "custom-theme-autofix",
                                    ButtonTone::Secondary,
                                    Some(IconName::Sparkles),
                                    Some("Auto-fix contrast"),
                                    Some("Adjust colors minimally to pass WCAG AA"),
                                )
                                .xsmall()
                                .on_click(move |_, window, cx| {
                                    let fixed = auto_fix_custom_theme(&current_custom);
                                    m_fix_contrast.update(cx, |this, cx| {
                                        this.set_palette(fixed, radius, window, cx);
                                    });
                                }),
                            )
                        });

                    let save_row = div()
                        .w_full()
                        .flex()
                        .flex_row()
                        .flex_wrap()
                        .items_center()
                        .gap(px(SP_8))
                        .child(input_shell(
                            &tokens,
                            Input::new(&self.theme_name_input)
                                .appearance(false)
                                .bordered(false),
                        ))
                        .child(
                            kit_btn(
                                "custom-theme-save",
                                ButtonTone::Accent,
                                Some(IconName::Check),
                                Some("Save Theme"),
                                Some("Save colors, rounding, density, and scale as a named theme"),
                            )
                            .xsmall()
                            .on_click(move |_, _, cx| {
                                m_save_theme.update(cx, |this, cx| {
                                    let name = this.theme_name_input.read(cx).value();
                                    let edit = ThemeEdit::Save(
                                        &name,
                                        this.picker_colors(cx),
                                        this.radius(cx),
                                    );
                                    if this.edit_theme(edit, cx) {
                                        this.feedback = Some((false, "Theme saved.".into()));
                                    }
                                });
                            }),
                        );

                    div()
                        .w_full()
                        .p(px(SP_12))
                        .rounded(px(tokens.radius_md()))
                        .bg(tokens.surface(SurfaceLayer::Layer1))
                        .border_1()
                        .border_color(tokens.border)
                        .flex()
                        .flex_col()
                        .gap(px(SP_8))
                        .child(
                            div()
                                .w_full()
                                .flex()
                                .flex_row()
                                .items_center()
                                .justify_between()
                                .child(
                                    div()
                                        .text_size(px(tokens.text(TYPE_BODY_S)))
                                        .font_weight(WEIGHT_BOLD)
                                        .text_color(tokens.text_primary)
                                        .child("Custom Theme"),
                                )
                                .child(
                                    kit_btn(
                                        "custom-theme-reset",
                                        ButtonTone::Quiet,
                                        None,
                                        Some("Reset"),
                                        Some("Reset custom colors and corner radius to defaults"),
                                    )
                                    .xsmall()
                                    .on_click(
                                        move |_, window, cx| {
                                            m_reset_theme.update(cx, |this, cx| {
                                                this.set_palette(
                                                    CustomThemeColors::default(),
                                                    DEFAULT_CORNER_RADIUS,
                                                    window,
                                                    cx,
                                                );
                                            });
                                        },
                                    ),
                                ),
                        )
                        .child(starters)
                        .child(picker_grid)
                        .child(contrast_bar)
                        .child(save_row)
                });

                let saved_themes_panel = (!prefs.saved_themes.is_empty()).then(|| {
                    let mut list =
                        div()
                            .w_full()
                            .flex()
                            .flex_col()
                            .gap(px(SP_6))
                            .child(section_header(
                                &tokens,
                                &format!("Saved Themes ({})", prefs.saved_themes.len()),
                            ));
                    for (idx, theme) in prefs.saved_themes.iter().enumerate() {
                        let is_active = prefs.theme_preset == ThemePreset::Custom
                            && prefs.active_theme_id.as_deref() == Some(theme.id.as_str());
                        let (l1, l2, acc) = S2Tokens::preset_swatch_for(
                            tokens.mode,
                            ThemePreset::Custom,
                            &theme.colors,
                        );
                        let m_apply = modal.clone();
                        let sh_del = modal.clone();
                        let apply_id = theme.id.clone();
                        let del_id = theme.id.clone();
                        list = list.child(
                            div()
                                .id(("saved-theme-card", idx))
                                .w_full()
                                .p(px(SP_8))
                                .rounded(px(tokens.radius_md()))
                                .bg(if is_active {
                                    tokens.selected_bg
                                } else {
                                    tokens.surface(SurfaceLayer::Layer1)
                                })
                                .border_1()
                                .border_color(if is_active {
                                    tokens.accent
                                } else {
                                    tokens.border
                                })
                                .flex()
                                .flex_row()
                                .flex_wrap()
                                .items_center()
                                .justify_between()
                                .gap(px(SP_8))
                                .child(
                                    row_peer(&tokens)
                                        .flex_1()
                                        .min_w(px(180.0))
                                        .child(swatch_dots(&tokens, l1, l2, acc))
                                        .child(
                                            div()
                                                .flex_1()
                                                .min_w_0()
                                                .flex()
                                                .flex_col()
                                                .gap(px(1.0))
                                                .child(
                                                    div()
                                                        .truncate()
                                                        .text_size(px(tokens.text(TYPE_BODY_S)))
                                                        .font_weight(WEIGHT_BOLD)
                                                        .text_color(tokens.text_primary)
                                                        .child(theme.name.clone()),
                                                )
                                                .child(
                                                    div()
                                                        .text_size(px(tokens.text(TYPE_DETAIL)))
                                                        .text_color(tokens.text_muted)
                                                        .child(format!(
                                                            "{}px radius · {} · {}",
                                                            theme.corner_radius,
                                                            theme.density.label(),
                                                            theme.ui_scale.short_label(),
                                                        )),
                                                ),
                                        ),
                                )
                                .child(
                                    row_bond(&tokens)
                                        .child(
                                            kit_btn(
                                                ("saved-theme-apply", idx),
                                                if is_active {
                                                    ButtonTone::Quiet
                                                } else {
                                                    ButtonTone::Secondary
                                                },
                                                None,
                                                Some(if is_active { "Applied" } else { "Apply" }),
                                                Some("Apply saved theme"),
                                            )
                                            .xsmall()
                                            .on_click(
                                                move |_, window, cx| {
                                                    m_apply.update(cx, |this, cx| {
                                                        this.apply_saved_theme(
                                                            &apply_id, window, cx,
                                                        );
                                                    });
                                                },
                                            ),
                                        )
                                        .child(
                                            kit_btn(
                                                ("saved-theme-delete", idx),
                                                ButtonTone::Quiet,
                                                Some(IconName::Trash),
                                                None,
                                                Some("Delete saved theme"),
                                            )
                                            .xsmall()
                                            .on_click(
                                                move |_, _, cx| {
                                                    sh_del.update(cx, |this, cx| {
                                                        this.edit_theme(
                                                            ThemeEdit::Delete(&del_id),
                                                            cx,
                                                        );
                                                    });
                                                },
                                            ),
                                        ),
                                ),
                        );
                    }
                    list
                });

                div()
                    .flex()
                    .flex_col()
                    .gap(px(SP_4))
                    .child(theme_header)
                    .child(theme_cards)
                    .when_some(custom_theme_panel, |el, panel| el.child(panel))
                    .when_some(saved_themes_panel, |el, panel| el.child(panel))
                    .child(setting_row(
                        &tokens,
                        "Color mode",
                        "Follow system appearance or force Light / Dark mode.",
                        appearance_control,
                    ))
                    .child(hairline_h(&tokens))
                    .child(section_header(&tokens, "Density, Sizing & Layout"))
                    .child(setting_row(
                        &tokens,
                        "Corner radius",
                        "Adjust control and container rounding (0 px sharp to 24 px soft).",
                        radius_control,
                    ))
                    .child(setting_row(
                        &tokens,
                        "Information density",
                        "Adjust row height and spacing across the sidebar, list, and reader.",
                        density_control,
                    ))
                    .child(setting_row(
                        &tokens,
                        "Interface scale",
                        "Scale typography, icons, and reading column width.",
                        scale_control,
                    ))
                    .child(setting_row(
                        &tokens,
                        "Reading pane layout",
                        "Full list, Right split, or Below split (F8).",
                        layout_control,
                    ))
                    .child(setting_row(
                        &tokens,
                        "Default reader mode",
                        "Original rich HTML, Clean formatted view, or selectable Plain Text (V).",
                        reader_control,
                    ))
                    .child(hairline_h(&tokens))
                    .child(section_header(&tokens, "Reader & Privacy"))
                    .child(setting_row(
                        &tokens,
                        "Remote images",
                        "Auto-load remote images for all messages, or require manual trust per sender.",
                        Switch::new("settings-auto-load-images")
                            .small()
                            .checked(prefs.auto_load_images)
                            .label(if prefs.auto_load_images {
                                "Allow all"
                            } else {
                                "Manual only"
                            })
                            .on_change(move |_, _, cx| {
                                sh_img.update(cx, |s, cx| {
                                    s.toggle_auto_load_images();
                                    cx.notify();
                                });
                            }),
                    ))
                    .child(setting_row(
                        &tokens,
                        "Sender context panel",
                        "Show sender avatar, DMARC verification, and recent threads.",
                        Switch::new("settings-sender-panel")
                            .small()
                            .checked(prefs.show_sender_panel)
                            .on_change(move |_, _, cx| {
                                sh_pnl.update(cx, |s, cx| {
                                    s.toggle_sender_panel();
                                    cx.notify();
                                });
                            }),
                    ))
                    .child(setting_row(
                        &tokens,
                        "Reduced motion",
                        "Minimize UI transitions and motion effects.",
                        Switch::new("settings-reduced-motion")
                            .small()
                            .checked(prefs.reduced_motion)
                            .on_change(move |_, _, cx| {
                                sh_mot.update(cx, |s, cx| {
                                    s.toggle_reduced_motion();
                                    cx.notify();
                                });
                            }),
                    ))
            }

            SettingsTab::Signatures => {
                let mut body = div()
                    .flex()
                    .flex_col()
                    .gap(px(SP_8))
                    .child(section_header(&tokens, "Signatures by Email Account (Spark-style)"))
                    .child(
                        div()
                            .text_size(px(tokens.text(TYPE_DETAIL)))
                            .text_color(tokens.text_muted)
                            .child("Choose the default signature for each email address. Switching From: in the Composer swaps automatically."),
                    );

                let sig_options: Vec<(String, String)> = signatures
                    .iter()
                    .map(|s| (s.id.clone(), format!("{} · {}", s.name, s.style.label())))
                    .collect();

                for (idx, acct) in accounts.iter().enumerate() {
                    let assigned = acct_sig_defaults
                        .iter()
                        .find(|(aid, _)| aid == &acct.id)
                        .and_then(|(_, sid)| sid.clone());
                    let aid = acct.id.clone();
                    let sh = store_handle.clone();
                    let subtitle = if acct.label.is_empty() {
                        "Connected email account"
                    } else {
                        &acct.label
                    };
                    body = body.child(account_default_row(
                        ("settings-acct-sig", idx),
                        &tokens,
                        &acct.email,
                        subtitle,
                        Some(IconName::Sparkles),
                        "No signature",
                        "Swap default signature for this account",
                        assigned,
                        sig_options.clone(),
                        move |picked, cx| {
                            let a = aid.clone();
                            sh.update(cx, |s, cx| {
                                s.set_default_signature(&a, picked);
                                cx.notify();
                            });
                        },
                    ));
                }

                let m_new = modal.clone();
                body = body.child(hairline_h(&tokens)).child(library_header(
                    &tokens,
                    "Saved Signatures Library",
                    "settings-sig-new",
                    "New Signature",
                    "Create a structured or custom HTML signature",
                    move |window, cx| {
                        m_new.update(cx, |this, cx| {
                            this.sig_form.start_new(window, cx);
                            cx.notify();
                        });
                    },
                ));

                if self.sig_form.sig_edit_id.is_some() {
                    let m_st = modal.clone();
                    let m_col = modal.clone();
                    let m_dk = modal.clone();
                    let m_cd = modal.clone();
                    let m_save = modal.clone();
                    let m_cancel = modal.clone();
                    body = body.child(inline_editor_card(
                        &tokens,
                        "Live Signature Studio",
                        self.sig_form.render_style_picker(
                            "settings-sig-style",
                            &tokens,
                            move |st, cx| {
                                m_st.update(cx, |this, cx| {
                                    this.sig_form.style = st;
                                    if st == crate::store::SignatureStyle::CustomHtml {
                                        this.sig_form.show_html_code = true;
                                    }
                                    cx.notify();
                                });
                            },
                        ),
                        self.sig_form.render_live_studio(
                            "settings-sig-live",
                            &tokens,
                            window,
                            cx,
                            640.0,
                            136.0,
                            move |cx| {
                                m_dk.update(cx, |this, cx| {
                                    this.sig_form.preview_dark = !this.sig_form.preview_dark;
                                    cx.notify();
                                });
                            },
                            move |cx| {
                                m_cd.update(cx, |this, cx| {
                                    this.sig_form.show_html_code = !this.sig_form.show_html_code;
                                    cx.notify();
                                });
                            },
                        ),
                        Some(
                            self.sig_form
                                .render_accent_picker(
                                    "settings-sig-accent",
                                    &tokens,
                                    move |hex, cx| {
                                        m_col.update(cx, |this, cx| {
                                            this.sig_form.accent_hex = hex;
                                            cx.notify();
                                        });
                                    },
                                )
                                .into_any_element(),
                        ),
                        "settings-sig-cancel",
                        "settings-sig-save",
                        "Save Signature",
                        move |_, cx| {
                            m_cancel.update(cx, |this, cx| {
                                this.sig_form.sig_edit_id = None;
                                cx.notify();
                            });
                        },
                        move |_, cx| {
                            m_save.update(cx, |this, cx| {
                                let sig = this.sig_form.to_signature(cx);
                                this.store.update(cx, |s, cx| {
                                    s.save_signature(sig);
                                    cx.notify();
                                });
                                this.sig_form.sig_edit_id = None;
                                cx.notify();
                            });
                        },
                    ));
                }

                for (idx, sig) in signatures.iter().enumerate() {
                    let accent = parse_css_color(&sig.accent_hex).unwrap_or(tokens.accent);
                    let sig_edit = sig.clone();
                    let m_edit = modal.clone();
                    let sh_del = store_handle.clone();
                    let del_id = sig.id.clone();
                    let subtitle = signature_subtitle(sig);
                    body = body.child(library_item_card(
                        "settings-sig-card",
                        idx,
                        &tokens,
                        Some(accent),
                        &sig.name,
                        (sig.style.label(), tokens.accent_soft, tokens.accent),
                        &subtitle,
                        "Delete signature",
                        move |window, cx| {
                            let s = sig_edit.clone();
                            m_edit.update(cx, |this, cx| {
                                this.sig_form.load(&s, window, cx);
                                cx.notify();
                            });
                        },
                        move |_, cx| {
                            let id = del_id.clone();
                            sh_del.update(cx, |s, cx| {
                                s.delete_signature(&id);
                                cx.notify();
                            });
                        },
                    ));
                }
                body
            }

            SettingsTab::Templates => {
                let mut body = div()
                    .flex()
                    .flex_col()
                    .gap(px(SP_8))
                    .child(section_header(&tokens, "Default Reusable Body by Account"))
                    .child(
                        div()
                            .text_size(px(tokens.text(TYPE_DETAIL)))
                            .text_color(tokens.text_muted)
                            .child("Pick a reusable email body (Markdown, aligned CSS, or HTML card) to auto-fill every time you hit Compose for an account."),
                    );

                let tpl_options: Vec<(String, String)> = snippets
                    .iter()
                    .map(|t| (t.id.clone(), t.name.clone()))
                    .collect();

                for (idx, acct) in accounts.iter().enumerate() {
                    let assigned = acct_tpl_defaults
                        .iter()
                        .find(|(aid, _)| aid == &acct.id)
                        .and_then(|(_, tid)| tid.clone());
                    let aid = acct.id.clone();
                    let sh = modal.clone();
                    let subtitle = if acct.label.is_empty() {
                        "Auto-filled on new Compose"
                    } else {
                        &acct.label
                    };
                    body = body.child(account_default_row(
                        ("settings-acct-tpl", idx),
                        &tokens,
                        &acct.email,
                        subtitle,
                        None,
                        "Blank email",
                        "Choose default reusable body for this account",
                        assigned,
                        tpl_options.clone(),
                        move |picked, cx| {
                            sh.update(cx, |this, cx| {
                                this.save_change(cx, |store| {
                                    store.set_default_snippet(&aid, picked)
                                });
                            });
                        },
                    ));
                }

                let m_new = modal.clone();
                body = body.child(hairline_h(&tokens)).child(library_header(
                    &tokens,
                    "Reusable Email Body Library",
                    "settings-tpl-new",
                    "New Template",
                    "Create a reusable email body template",
                    move |window, cx| {
                        m_new.update(cx, |this, cx| {
                            this.tpl_form.start_new(window, cx);
                            cx.notify();
                        });
                    },
                ));

                if self.tpl_form.tpl_edit_id.is_some() {
                    let m_al = modal.clone();
                    let m_fnt = modal.clone();
                    let m_save = modal.clone();
                    let m_cancel = modal.clone();
                    body = body.child(inline_editor_card(
                        &tokens,
                        "Edit Reusable Body",
                        self.tpl_form.render_style_controls(
                            "settings-tpl-ctrl",
                            &tokens,
                            move |al, cx| {
                                m_al.update(cx, |this, cx| {
                                    this.tpl_form.align = al;
                                    cx.notify();
                                });
                            },
                            move |fnt, cx| {
                                m_fnt.update(cx, |this, cx| {
                                    this.tpl_form.font = fnt;
                                    cx.notify();
                                });
                            },
                        ),
                        self.tpl_form.render_fields(&tokens, 130.0),
                        None,
                        "settings-tpl-cancel",
                        "settings-tpl-save",
                        "Save Template",
                        move |_, cx| {
                            m_cancel.update(cx, |this, cx| {
                                this.tpl_form.tpl_edit_id = None;
                                this.feedback = None;
                                cx.notify();
                            });
                        },
                        move |_, cx| {
                            m_save.update(cx, |this, cx| {
                                let tpl = this.tpl_form.to_snippet(cx);
                                if this.save_change(cx, |store| store.save_snippet(tpl, None)) {
                                    this.tpl_form.tpl_edit_id = None;
                                }
                            });
                        },
                    ));
                }

                for (idx, tpl) in snippets.iter().enumerate() {
                    let tpl_edit = tpl.clone();
                    let m_edit = modal.clone();
                    let sh_del = modal.clone();
                    let del_id = tpl.id.clone();
                    let preview_line: String = tpl
                        .body
                        .lines()
                        .next()
                        .unwrap_or("")
                        .chars()
                        .take(90)
                        .collect();
                    let subtitle = if tpl.subject.trim().is_empty() {
                        preview_line
                    } else {
                        format!("Subject: {} — {preview_line}", tpl.subject.trim())
                    };
                    let badge_text = format!("{} · {}", tpl.align.label(), tpl.font.label());
                    body = body.child(library_item_card(
                        "settings-tpl-card",
                        idx,
                        &tokens,
                        None,
                        &tpl.name,
                        (&badge_text, tokens.gray_100, tokens.text_muted),
                        &subtitle,
                        "Delete template",
                        move |window, cx| {
                            let t = tpl_edit.clone();
                            m_edit.update(cx, |this, cx| {
                                this.tpl_form.load(&t, window, cx);
                                cx.notify();
                            });
                        },
                        move |_, cx| {
                            sh_del.update(cx, |this, cx| {
                                this.save_change(cx, |store| store.delete_snippet(&del_id));
                            });
                        },
                    ));
                }
                body
            }

            SettingsTab::Keybinds => {
                let sh_reset_all = store_handle.clone();
                let has_custom = !prefs.custom_keybinds.is_empty();
                let mut body = div()
                    .flex()
                    .flex_col()
                    .gap(px(SP_8))
                    .child(
                        div()
                            .w_full()
                            .flex()
                            .flex_row()
                            .items_center()
                            .justify_between()
                            .gap(px(SP_8))
                            .child(section_header(&tokens, "Custom Keyboard Shortcuts"))
                            .when(has_custom, |el| {
                                el.child(
                                    kit_btn(
                                        "settings-keybinds-reset-all",
                                        ButtonTone::Secondary,
                                        None,
                                        Some("Reset All Defaults"),
                                        Some("Restore every shortcut to its built-in default"),
                                    )
                                    .xsmall()
                                    .on_click(move |_, _, cx| {
                                        let updated = sh_reset_all.update(cx, |s, cx| {
                                            s.reset_all_keybinds();
                                            let p = s.prefs().clone();
                                            cx.notify();
                                            p
                                        });
                                        bind_shortcuts(cx, &updated);
                                    }),
                                )
                            }),
                    )
                    .child(
                        div()
                            .text_size(px(tokens.text(TYPE_DETAIL)))
                            .text_color(tokens.text_muted)
                            .child(if self.recording_keybind_id.is_some() {
                                "Press any key or chord (e.g. Ctrl+Shift+A) to assign. Press Esc to cancel."
                            } else {
                                "Click any keycap to rebind live across MegaMail. Changes take effect immediately."
                            }),
                    );

                let mut last_cat: &str = "";
                for (idx, spec) in KEYBIND_SPECS.iter().enumerate() {
                    if spec.category != last_cat {
                        last_cat = spec.category;
                        body = body.child(
                            div()
                                .pt(px(SP_6))
                                .text_size(px(tokens.text(TYPE_DETAIL)))
                                .font_weight(WEIGHT_BOLD)
                                .text_color(tokens.text_muted)
                                .child(spec.category.to_ascii_uppercase()),
                        );
                    }
                    let is_recording = self.recording_keybind_id == Some(spec.id);
                    let custom_val = prefs.custom_keybinds.get(spec.id).map(String::as_str);
                    let effective = custom_val.unwrap_or(spec.default_key);
                    let is_overridden =
                        custom_val.is_some_and(|v| !v.eq_ignore_ascii_case(spec.default_key));
                    let label_key = if is_recording {
                        "Press keys…".to_owned()
                    } else {
                        display_keystroke(effective)
                    };

                    let m_rec = modal.clone();
                    let sh_rst = store_handle.clone();
                    let cmd_id = spec.id;

                    body =
                        body.child(
                            div()
                                .w_full()
                                .px(px(SP_8))
                                .py(px(SP_6))
                                .rounded(px(tokens.radius_md()))
                                .bg(if is_recording {
                                    tokens.accent_soft
                                } else {
                                    tokens.surface(SurfaceLayer::Layer1)
                                })
                                .border_1()
                                .border_color(if is_recording {
                                    tokens.accent
                                } else {
                                    tokens.border
                                })
                                .flex()
                                .flex_row()
                                .items_center()
                                .justify_between()
                                .gap(px(SP_8))
                                .child(
                                    div()
                                        .flex_1()
                                        .min_w_0()
                                        .text_size(px(tokens.text(TYPE_BODY_S)))
                                        .text_color(tokens.text_primary)
                                        .child(spec.label),
                                )
                                .child(
                                    row_peer(&tokens)
                                        .when(is_overridden, |r| {
                                            r.child(
                                                kit_btn(
                                                    ("kb-reset", idx),
                                                    ButtonTone::Quiet,
                                                    None,
                                                    Some("Reset"),
                                                    Some("Restore default keybind"),
                                                )
                                                .xsmall()
                                                .on_click(move |_, _, cx| {
                                                    let updated = sh_rst.update(cx, |s, cx| {
                                                        s.set_custom_keybind(cmd_id, None);
                                                        let p = s.prefs().clone();
                                                        cx.notify();
                                                        p
                                                    });
                                                    bind_shortcuts(cx, &updated);
                                                }),
                                            )
                                        })
                                        .child(
                                            div()
                                                .id(("kb-bind-btn", idx))
                                                .cursor_pointer()
                                                .on_click(move |_, window, cx| {
                                                    m_rec.update(cx, |this, cx| {
                                                        this.recording_keybind_id = if this
                                                            .recording_keybind_id
                                                            == Some(cmd_id)
                                                        {
                                                            None
                                                        } else {
                                                            Some(cmd_id)
                                                        };
                                                        window.focus(&this.focus_handle, cx);
                                                        cx.notify();
                                                    });
                                                })
                                                .child(if is_recording {
                                                    div()
                                                        .px(px(SP_8))
                                                        .py(px(3.0))
                                                        .rounded(px(tokens.radius_md()))
                                                        .bg(tokens.accent)
                                                        .text_color(tokens.on_accent)
                                                        .text_size(px(tokens.text(TYPE_DETAIL)))
                                                        .font_weight(WEIGHT_BOLD)
                                                        .child(label_key)
                                                } else {
                                                    kbd_hint(&tokens, &label_key)
                                                }),
                                        ),
                                ),
                        );
                }

                body
            }

            SettingsTab::Rules => {
                let sh_run = store_handle.clone();
                let m_add = modal.clone();
                let mut body = div()
                    .flex()
                    .flex_col()
                    .gap(px(SP_8))
                    .child(
                        div()
                            .w_full()
                            .flex()
                            .flex_row()
                            .flex_wrap()
                            .items_center()
                            .justify_between()
                            .gap(px(SP_8))
                            .child(section_header(&tokens, "Auto-Rules & Server Hygiene"))
                            .child(
                                row_bond(&tokens)
                                    .child(
                                        kit_btn(
                                            "settings-rule-new-btn",
                                            ButtonTone::Secondary,
                                            Some(IconName::SquarePen),
                                            Some(if self.show_new_rule {
                                                "Hide Form"
                                            } else {
                                                "New Rule"
                                            }),
                                            Some("Create a new automatic sender rule"),
                                        )
                                        .xsmall()
                                        .on_click(move |_, _, cx| {
                                            m_add.update(cx, |this, cx| {
                                                this.show_new_rule = !this.show_new_rule;
                                                cx.notify();
                                            });
                                        }),
                                    )
                                    .when(organizing, |el| {
                                        el.child(
                                            row_bond(&tokens)
                                                .child(Spinner::new().xsmall().color(tokens.accent))
                                                .child(
                                                    div()
                                                        .text_size(px(tokens.text(TYPE_DETAIL)))
                                                        .text_color(tokens.accent)
                                                        .child("Sweeping IMAP…"),
                                                ),
                                        )
                                    })
                                    .child(
                                        kit_btn(
                                            "settings-rules-run-now",
                                            ButtonTone::Accent,
                                            Some(IconName::Sparkles),
                                            Some(if organizing {
                                                "Organizing…"
                                            } else {
                                                "Run Auto-Organize Now"
                                            }),
                                            Some("Sweep all accounts live on IMAP: wipe CI bots, strip bogus Gmail Important labels & apply category labels"),
                                        )
                                        .xsmall()
                                        .on_click(move |_, _, cx| {
                                            sh_run.update(cx, |s, cx| {
                                                s.run_auto_organize_now();
                                                cx.notify();
                                            });
                                        }),
                                    ),
                            ),
                    )
                    .child(
                        div()
                            .text_size(px(tokens.text(TYPE_DETAIL)))
                            .text_color(tokens.text_muted)
                            .child("Enabled rules run automatically on newly arriving mail AND across full server history when you click Run Auto-Organize Now. Changes apply on your real Gmail / Purelymail / Yahoo servers."),
                    );

                if self.show_new_rule {
                    let m_act = modal.clone();
                    let m_save = modal.clone();
                    let m_cancel = modal.clone();
                    let action_options: [(&str, RuleActionChoice); 4] = [
                        (RuleActionChoice::Trash.label(), RuleActionChoice::Trash),
                        (RuleActionChoice::Archive.label(), RuleActionChoice::Archive),
                        (
                            RuleActionChoice::StripGmailImportant.label(),
                            RuleActionChoice::StripGmailImportant,
                        ),
                        (
                            RuleActionChoice::CopyLabel.label(),
                            RuleActionChoice::CopyLabel,
                        ),
                    ];
                    let action_row = div().child(segmented_pills(
                        "rule-act-choice",
                        &tokens,
                        self.rule_action_choice,
                        &action_options,
                        move |choice, cx| {
                            m_act.update(cx, |this, cx| {
                                this.rule_action_choice = choice;
                                cx.notify();
                            });
                        },
                    ));

                    let show_label = self.rule_action_choice == RuleActionChoice::CopyLabel;
                    let form_fields = div()
                        .w_full()
                        .flex()
                        .flex_col()
                        .gap(px(SP_6))
                        .child(input_shell(
                            &tokens,
                            Input::new(&self.rule_name_input)
                                .appearance(false)
                                .bordered(false),
                        ))
                        .child(input_shell(
                            &tokens,
                            Input::new(&self.rule_patterns_input)
                                .appearance(false)
                                .bordered(false),
                        ))
                        .when(show_label, |el| {
                            el.child(input_shell(
                                &tokens,
                                Input::new(&self.rule_label_input)
                                    .appearance(false)
                                    .bordered(false),
                            ))
                        });

                    body = body.child(inline_editor_card(
                        &tokens,
                        "Add Auto-Rule",
                        action_row,
                        form_fields,
                        None,
                        "settings-rule-cancel",
                        "settings-rule-save",
                        "Save Rule",
                        move |_, cx| {
                            m_cancel.update(cx, |this, cx| {
                                this.show_new_rule = false;
                                cx.notify();
                            });
                        },
                        move |window, cx| {
                            m_save.update(cx, |this, cx| {
                                let name = this.rule_name_input.read(cx).value().trim().to_owned();
                                let pats: Vec<String> = this
                                    .rule_patterns_input
                                    .read(cx)
                                    .value()
                                    .split(',')
                                    .map(|s| s.trim().to_owned())
                                    .filter(|s| !s.is_empty())
                                    .collect();
                                if pats.is_empty() {
                                    return;
                                }
                                let lbl = this.rule_label_input.read(cx).value().trim().to_owned();
                                let action = match this.rule_action_choice {
                                    RuleActionChoice::Trash => AutoRuleAction::Trash,
                                    RuleActionChoice::Archive => AutoRuleAction::Archive,
                                    RuleActionChoice::StripGmailImportant => {
                                        AutoRuleAction::StripGmailImportant
                                    }
                                    RuleActionChoice::CopyLabel => {
                                        AutoRuleAction::CopyLabel(if lbl.is_empty() {
                                            "Auto-Labeled".into()
                                        } else {
                                            lbl
                                        })
                                    }
                                };
                                let gmail_only = matches!(
                                    action,
                                    AutoRuleAction::StripGmailImportant
                                        | AutoRuleAction::CopyLabel(_)
                                );
                                let rule = AutoRule {
                                    id: crate::views::signature_editor::make_timestamp_id("rule"),
                                    name: if name.is_empty() {
                                        pats.first()
                                            .cloned()
                                            .unwrap_or_else(|| "Custom Rule".into())
                                    } else {
                                        name
                                    },
                                    description: format!("Matches: {}", pats.join(", ")),
                                    enabled: true,
                                    gmail_only,
                                    sender_patterns: pats,
                                    subject_patterns: Vec::new(),
                                    exclude_patterns: Vec::new(),
                                    action,
                                };
                                this.store.update(cx, |s, cx| {
                                    s.save_rule(rule);
                                    cx.notify();
                                });
                                this.rule_name_input
                                    .update(cx, |i, cx| i.set_value("", window, cx));
                                this.rule_patterns_input
                                    .update(cx, |i, cx| i.set_value("", window, cx));
                                this.rule_label_input
                                    .update(cx, |i, cx| i.set_value("", window, cx));
                                this.show_new_rule = false;
                                cx.notify();
                            });
                        },
                    ));
                }

                for (idx, rule) in rules.iter().enumerate() {
                    let sh_tog = store_handle.clone();
                    let sh_del = store_handle.clone();
                    let rid_tog = rule.id.clone();
                    let rid_del = rule.id.clone();
                    let badge_text = rule.action.badge();
                    let (badge_bg, badge_fg) = match rule.action {
                        AutoRuleAction::Trash => (tokens.negative_soft, tokens.negative),
                        AutoRuleAction::StripGmailImportant => (tokens.notice_soft, tokens.notice),
                        _ => (tokens.accent_soft, tokens.accent),
                    };
                    let preview_pats = if rule.sender_patterns.len() > 5 {
                        format!(
                            "{} +{} more",
                            rule.sender_patterns[..5].join(", "),
                            rule.sender_patterns.len() - 5
                        )
                    } else {
                        rule.sender_patterns.join(", ")
                    };

                    body = body.child(
                        div()
                            .id(("settings-rule-card", idx))
                            .w_full()
                            .p(px(SP_8))
                            .rounded(px(tokens.radius_md()))
                            .bg(tokens.surface(SurfaceLayer::Layer1))
                            .border_1()
                            .border_color(if rule.enabled {
                                tokens.border_strong
                            } else {
                                tokens.border
                            })
                            .flex()
                            .flex_row()
                            .items_center()
                            .justify_between()
                            .gap(px(SP_8))
                            .child(
                                div()
                                    .flex_1()
                                    .min_w_0()
                                    .flex()
                                    .flex_col()
                                    .gap(px(3.0))
                                    .child(
                                        row_bond(&tokens)
                                            .child(
                                                div()
                                                    .text_size(px(tokens.text(TYPE_BODY_S)))
                                                    .font_weight(WEIGHT_BOLD)
                                                    .text_color(tokens.text_primary)
                                                    .child(rule.name.clone()),
                                            )
                                            .child(pill_tag(
                                                &tokens, badge_bg, badge_fg, badge_text,
                                            )),
                                    )
                                    .child(
                                        div()
                                            .text_size(px(tokens.text(TYPE_DETAIL)))
                                            .text_color(tokens.text_secondary)
                                            .child(rule.description.clone()),
                                    )
                                    .when(!preview_pats.is_empty(), |el| {
                                        el.child(
                                            div()
                                                .truncate()
                                                .text_size(px(tokens.text(TYPE_DETAIL)))
                                                .text_color(tokens.text_muted)
                                                .child(format!("Senders: {preview_pats}")),
                                        )
                                    }),
                            )
                            .child(
                                row_bond(&tokens)
                                    .child(
                                        Switch::new(("rule-toggle", idx))
                                            .small()
                                            .checked(rule.enabled)
                                            .accessibility_label(format!("Toggle {}", rule.name))
                                            .on_change(move |_, _, cx| {
                                                let id = rid_tog.clone();
                                                sh_tog.update(cx, |s, cx| {
                                                    s.toggle_rule(&id);
                                                    cx.notify();
                                                });
                                            }),
                                    )
                                    .child(
                                        kit_btn(
                                            ("rule-delete", idx),
                                            ButtonTone::Quiet,
                                            Some(IconName::Trash),
                                            None,
                                            Some("Delete rule"),
                                        )
                                        .xsmall()
                                        .on_click(
                                            move |_, _, cx| {
                                                let id = rid_del.clone();
                                                sh_del.update(cx, |s, cx| {
                                                    s.delete_rule(&id);
                                                    cx.notify();
                                                });
                                            },
                                        ),
                                    ),
                            ),
                    );
                }
                body
            }
        };

        let m_tabs = modal.clone();
        let m_close = modal;
        let header = div()
            .w_full()
            .min_h(px(52.0))
            .px(px(SP_16))
            .py(px(SP_6))
            .flex()
            .flex_row()
            .flex_wrap()
            .items_center()
            .justify_between()
            .gap(px(SP_12))
            .child(
                div()
                    .flex()
                    .flex_row()
                    .items_center()
                    .gap(px(SP_8))
                    .child(icons::icon(IconName::Settings, 16.0, tokens.text_primary))
                    .child(
                        div()
                            .text_size(px(tokens.text(TYPE_TITLE_M)))
                            .font_weight(WEIGHT_BOLD)
                            .text_color(tokens.text_primary)
                            .child("Settings"),
                    ),
            )
            .child(
                TabBar::new("settings-tabs")
                    .max_w_full()
                    .min_w_0()
                    .segmented()
                    .xsmall()
                    .selected_index(active_tab.index())
                    .on_click(move |&idx, _, cx| {
                        m_tabs.update(cx, |this, cx| {
                            this.tab = SettingsTab::from_index(idx);
                            this.feedback = None;
                            cx.notify();
                        });
                    })
                    .children([
                        Tab::new().label("General"),
                        Tab::new().label("Signatures"),
                        Tab::new().label("Templates"),
                        Tab::new().label("Keybinds"),
                        Tab::new().label("Rules"),
                    ]),
            )
            .child(action_btn(
                "settings-close",
                &tokens,
                ButtonTone::Quiet,
                Some(IconName::Close),
                None,
                Some("Esc"),
                false,
                move |_, cx| m_close.update(cx, |_, cx| cx.emit(SettingsEvent::Close)),
            ))
            .when_some(self.feedback.as_ref(), |el, (is_error, message)| {
                el.child(
                    div()
                        .w_full()
                        .text_size(px(tokens.text(TYPE_BODY_S)))
                        .text_color(if *is_error {
                            tokens.negative
                        } else {
                            tokens.positive
                        })
                        .child(message.clone()),
                )
            });

        dialog_shell(
            &tokens,
            window,
            &self.focus_handle,
            DialogConfig {
                id: "settings-modal",
                max_w: 820.0,
                max_h: 860.0,
                align: DialogAlign::Center,
                height: DialogHeight::Intrinsic,
                body_mode: DialogBodyMode::Scroll,
                reduced_motion: reduced,
            },
            header,
            div().w_full().px(px(SP_16)).py(px(SP_12)).child(tab_body),
            None,
            cx.listener(Self::on_key_down),
            cx.listener(|_, _, _, cx| cx.emit(SettingsEvent::Close)),
        )
        .on_action(cx.listener(|this, _: &Escape, _window, cx| {
            if this.recording_keybind_id.take().is_some() {
                cx.notify();
            } else {
                cx.emit(SettingsEvent::Close);
            }
        }))
    }
}
