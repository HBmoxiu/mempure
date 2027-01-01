use crate::config::{AppConfig, Language, TrayClickAction, COLOR_TEXT_AUTO};
use crate::i18n::{language_native_name, strings_for, Strings};
use crate::render::{draw_fluent_icon, draw_ui_text, rgb_hex, rgba, RenderContext};
use std::mem::ManuallyDrop;
use windows::Foundation::Numerics::Matrix3x2;
use windows::Win32::Graphics::Direct2D::Common::{D2D1_COLOR_F, D2D_POINT_2F, D2D_RECT_F};
use windows::Win32::Graphics::Direct2D::{
    ID2D1HwndRenderTarget, D2D1_ANTIALIAS_MODE_PER_PRIMITIVE, D2D1_ELLIPSE,
    D2D1_LAYER_OPTIONS_NONE, D2D1_LAYER_PARAMETERS, D2D1_ROUNDED_RECT,
    D2D1_TEXT_ANTIALIAS_MODE_GRAYSCALE,
};
use windows::Win32::Graphics::DirectWrite::{
    DWRITE_FONT_WEIGHT, DWRITE_FONT_WEIGHT_MEDIUM, DWRITE_FONT_WEIGHT_NORMAL,
    DWRITE_PARAGRAPH_ALIGNMENT, DWRITE_PARAGRAPH_ALIGNMENT_CENTER, DWRITE_TEXT_ALIGNMENT,
    DWRITE_TEXT_ALIGNMENT_CENTER, DWRITE_TEXT_ALIGNMENT_LEADING,
};

pub const SETTINGS_WIDTH_DIP: f32 = 420.0;
pub const SETTINGS_HEIGHT_DIP: f32 = 480.0;

pub const ALL_LANGUAGES: [Language; 8] = [
    Language::Auto,
    Language::ZhCn,
    Language::ZhTw,
    Language::EnUs,
    Language::JaJp,
    Language::KoKr,
    Language::DeDe,
    Language::RuRu,
];

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum SettingsTab {
    #[default]
    General,
    Cleaning,
    Tray,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NumericField {
    AutoThreshold,
    AutoInterval,
    WarnThreshold,
    DangerThreshold,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OpenDropdown {
    Language,
    LeftClick,
    MiddleClick,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SettingsHit {
    // Header buttons
    BackToOverview,
    ResetAll,
    // Segmented 3-tab bar
    Tab(SettingsTab),
    // General
    ToggleAutostart,
    ToggleStartMinimized,
    ToggleConfirmClean,
    ToggleSkipUac,
    ToggleDropdown(OpenDropdown),
    SelectLanguage(Language),
    // Memory Cleaning
    ToggleAreaWorkingSets,
    ToggleAreaSystemCache,
    ToggleAreaStandbyLow,
    ToggleAreaModifiedFile,
    ToggleAreaRegistryCache,
    ToggleAreaCombineLists,
    ToggleAreaStandby,
    ToggleAreaModifiedPage,
    ToggleAutoThreshold,
    DecAutoThreshold,
    EditField(NumericField),
    IncAutoThreshold,
    ToggleAutoInterval,
    DecAutoInterval,
    IncAutoInterval,
    // Tray Icon (merged thresholds + appearance + mouse actions)
    PickColorWarning,
    DecWarnThreshold,
    IncWarnThreshold,
    PickColorDanger,
    DecDangerThreshold,
    IncDangerThreshold,
    PickColorText,
    PickFont,
    SelectLeftClick(TrayClickAction),
    SelectMiddleClick(TrayClickAction),
}

#[derive(Debug, Clone, Copy)]
pub struct SettingsHitRegion {
    pub target: SettingsHit,
    pub rect: D2D_RECT_F,
}

pub struct SettingsPaintState<'a> {
    pub config: &'a AppConfig,
    pub tab: SettingsTab,
    pub dark_mode: bool,
    pub has_backdrop: bool,
    pub hover: Option<SettingsHit>,
    pub focused: Option<SettingsHit>,
    pub open_dropdown: Option<OpenDropdown>,
    pub tab_anim: Option<(SettingsTab, f32)>,
    pub dropdown_anim: Option<(OpenDropdown, f32)>,
    pub editing_field: Option<NumericField>,
    pub edit_buffer: &'a str,
    pub edit_select_all: bool,
}

fn rect(left: f32, top: f32, width: f32, height: f32) -> D2D_RECT_F {
    D2D_RECT_F {
        left,
        top,
        right: left + width,
        bottom: top + height,
    }
}

fn point_in_rect(x: f32, y: f32, r: &D2D_RECT_F) -> bool {
    x >= r.left && x <= r.right && y >= r.top && y <= r.bottom
}

fn toggle_hit_rect(row: D2D_RECT_F) -> D2D_RECT_F {
    let sw_x = row.right - 50.0;
    let sw_y = (row.top + row.bottom) * 0.5 - 9.0;
    rect(sw_x - 6.0, sw_y - 5.0, 48.0, 28.0)
}

fn checkbox_hit_rect(row: D2D_RECT_F) -> D2D_RECT_F {
    let box_x = row.left + 14.0;
    let box_y = (row.top + row.bottom) * 0.5 - 7.5;
    let top = (box_y - 5.0).max(row.top + 1.0);
    let bottom = (box_y + 20.0).min(row.bottom - 1.0);
    rect(box_x - 6.0, top, 27.0, (bottom - top).max(15.0))
}

fn back_btn_rect() -> D2D_RECT_F {
    rect(14.0, 12.0, 32.0, 32.0)
}

fn reset_btn_rect() -> D2D_RECT_F {
    rect(336.0, 12.0, 70.0, 32.0)
}

fn tab_index(tab: SettingsTab) -> usize {
    match tab {
        SettingsTab::General => 0,
        SettingsTab::Cleaning => 1,
        SettingsTab::Tray => 2,
    }
}

fn identity_matrix() -> Matrix3x2 {
    Matrix3x2 {
        M11: 1.0,
        M12: 0.0,
        M21: 0.0,
        M22: 1.0,
        M31: 0.0,
        M32: 0.0,
    }
}

fn tab_pill_rect(idx: usize) -> D2D_RECT_F {
    rect(17.0 + (idx as f32) * 129.0, 53.0, 128.0, 28.0)
}

fn lang_dd_rect() -> D2D_RECT_F {
    rect(236.0, 336.0, 156.0, 28.0)
}

fn left_click_dd_rect() -> D2D_RECT_F {
    rect(250.0, 308.0, 142.0, 28.0)
}

fn middle_click_dd_rect() -> D2D_RECT_F {
    rect(250.0, 348.0, 142.0, 28.0)
}

fn dropdown_item_height(item_count: usize) -> f32 {
    if item_count > 4 {
        27.0
    } else {
        30.0
    }
}

fn dropdown_popup_rect(trigger: D2D_RECT_F, item_count: usize) -> (D2D_RECT_F, bool) {
    let item_h = dropdown_item_height(item_count);
    let menu_h = (item_count as f32) * item_h + 8.0;
    let w = trigger.right - trigger.left;
    if trigger.bottom + 4.0 + menu_h <= SETTINGS_HEIGHT_DIP - 1.0 {
        (rect(trigger.left, trigger.bottom + 4.0, w, menu_h), false)
    } else {
        (
            rect(trigger.left, (trigger.top - 4.0 - menu_h).max(88.0), w, menu_h),
            true,
        )
    }
}

fn dropdown_item_rect(trigger: D2D_RECT_F, idx: usize, item_count: usize) -> D2D_RECT_F {
    let (menu, _) = dropdown_popup_rect(trigger, item_count);
    let item_h = dropdown_item_height(item_count);
    rect(
        menu.left + 4.0,
        menu.top + 4.0 + (idx as f32) * item_h,
        (menu.right - menu.left) - 8.0,
        item_h,
    )
}

pub fn compute_settings_hit_regions(
    tab: SettingsTab,
    open_dropdown: Option<OpenDropdown>,
) -> Vec<SettingsHitRegion> {
    let mut regions = Vec::with_capacity(24);

    match (tab, open_dropdown) {
        (SettingsTab::General, Some(OpenDropdown::Language)) => {
            let trig = lang_dd_rect();
            regions.push(SettingsHitRegion {
                target: SettingsHit::ToggleDropdown(OpenDropdown::Language),
                rect: trig,
            });
            for (i, lang) in ALL_LANGUAGES.into_iter().enumerate() {
                regions.push(SettingsHitRegion {
                    target: SettingsHit::SelectLanguage(lang),
                    rect: dropdown_item_rect(trig, i, ALL_LANGUAGES.len()),
                });
            }
            return regions;
        }
        (SettingsTab::Tray, Some(OpenDropdown::LeftClick)) => {
            let trig = left_click_dd_rect();
            regions.push(SettingsHitRegion {
                target: SettingsHit::ToggleDropdown(OpenDropdown::LeftClick),
                rect: trig,
            });
            for (i, act) in [
                TrayClickAction::ShowFlyout,
                TrayClickAction::CleanMemory,
                TrayClickAction::None,
            ]
            .into_iter()
            .enumerate()
            {
                regions.push(SettingsHitRegion {
                    target: SettingsHit::SelectLeftClick(act),
                    rect: dropdown_item_rect(trig, i, 3),
                });
            }
            return regions;
        }
        (SettingsTab::Tray, Some(OpenDropdown::MiddleClick)) => {
            let trig = middle_click_dd_rect();
            regions.push(SettingsHitRegion {
                target: SettingsHit::ToggleDropdown(OpenDropdown::MiddleClick),
                rect: trig,
            });
            for (i, act) in [
                TrayClickAction::ShowFlyout,
                TrayClickAction::CleanMemory,
                TrayClickAction::None,
            ]
            .into_iter()
            .enumerate()
            {
                regions.push(SettingsHitRegion {
                    target: SettingsHit::SelectMiddleClick(act),
                    rect: dropdown_item_rect(trig, i, 3),
                });
            }
            return regions;
        }
        _ => {}
    }

    regions.push(SettingsHitRegion {
        target: SettingsHit::BackToOverview,
        rect: back_btn_rect(),
    });
    regions.push(SettingsHitRegion {
        target: SettingsHit::ResetAll,
        rect: reset_btn_rect(),
    });

    for (i, t) in [
        SettingsTab::General,
        SettingsTab::Cleaning,
        SettingsTab::Tray,
    ]
    .into_iter()
    .enumerate()
    {
        regions.push(SettingsHitRegion {
            target: SettingsHit::Tab(t),
            rect: tab_pill_rect(i),
        });
    }

    match tab {
        SettingsTab::General => {
            regions.push(SettingsHitRegion {
                target: SettingsHit::ToggleAutostart,
                rect: toggle_hit_rect(rect(14.0, 116.0, 392.0, 40.0)),
            });
            regions.push(SettingsHitRegion {
                target: SettingsHit::ToggleStartMinimized,
                rect: toggle_hit_rect(rect(14.0, 156.0, 392.0, 40.0)),
            });
            regions.push(SettingsHitRegion {
                target: SettingsHit::ToggleConfirmClean,
                rect: toggle_hit_rect(rect(14.0, 196.0, 392.0, 40.0)),
            });
            regions.push(SettingsHitRegion {
                target: SettingsHit::ToggleSkipUac,
                rect: toggle_hit_rect(rect(14.0, 236.0, 392.0, 54.0)),
            });
            regions.push(SettingsHitRegion {
                target: SettingsHit::ToggleDropdown(OpenDropdown::Language),
                rect: lang_dd_rect(),
            });
        }
        SettingsTab::Cleaning => {
            let areas = [
                SettingsHit::ToggleAreaWorkingSets,
                SettingsHit::ToggleAreaSystemCache,
                SettingsHit::ToggleAreaStandbyLow,
                SettingsHit::ToggleAreaModifiedFile,
                SettingsHit::ToggleAreaRegistryCache,
                SettingsHit::ToggleAreaCombineLists,
                SettingsHit::ToggleAreaStandby,
                SettingsHit::ToggleAreaModifiedPage,
            ];
            for (i, target) in areas.into_iter().enumerate() {
                regions.push(SettingsHitRegion {
                    target,
                    rect: checkbox_hit_rect(rect(14.0, 116.0 + (i as f32) * 28.0, 392.0, 28.0)),
                });
            }

            regions.push(SettingsHitRegion {
                target: SettingsHit::ToggleAutoThreshold,
                rect: checkbox_hit_rect(rect(14.0, 374.0, 272.0, 41.0)),
            });
            regions.push(SettingsHitRegion {
                target: SettingsHit::DecAutoThreshold,
                rect: rect(294.0, 383.0, 26.0, 24.0),
            });
            regions.push(SettingsHitRegion {
                target: SettingsHit::EditField(NumericField::AutoThreshold),
                rect: rect(320.0, 383.0, 46.0, 24.0),
            });
            regions.push(SettingsHitRegion {
                target: SettingsHit::IncAutoThreshold,
                rect: rect(366.0, 383.0, 26.0, 24.0),
            });

            regions.push(SettingsHitRegion {
                target: SettingsHit::ToggleAutoInterval,
                rect: checkbox_hit_rect(rect(14.0, 415.0, 272.0, 41.0)),
            });
            regions.push(SettingsHitRegion {
                target: SettingsHit::DecAutoInterval,
                rect: rect(294.0, 424.0, 26.0, 24.0),
            });
            regions.push(SettingsHitRegion {
                target: SettingsHit::EditField(NumericField::AutoInterval),
                rect: rect(320.0, 424.0, 46.0, 24.0),
            });
            regions.push(SettingsHitRegion {
                target: SettingsHit::IncAutoInterval,
                rect: rect(366.0, 424.0, 26.0, 24.0),
            });
        }
        SettingsTab::Tray => {
            regions.push(SettingsHitRegion {
                target: SettingsHit::PickColorWarning,
                rect: rect(248.0, 123.0, 36.0, 24.0),
            });
            regions.push(SettingsHitRegion {
                target: SettingsHit::DecWarnThreshold,
                rect: rect(294.0, 123.0, 26.0, 24.0),
            });
            regions.push(SettingsHitRegion {
                target: SettingsHit::EditField(NumericField::WarnThreshold),
                rect: rect(320.0, 123.0, 46.0, 24.0),
            });
            regions.push(SettingsHitRegion {
                target: SettingsHit::IncWarnThreshold,
                rect: rect(366.0, 123.0, 26.0, 24.0),
            });

            regions.push(SettingsHitRegion {
                target: SettingsHit::PickColorDanger,
                rect: rect(248.0, 161.0, 36.0, 24.0),
            });
            regions.push(SettingsHitRegion {
                target: SettingsHit::DecDangerThreshold,
                rect: rect(294.0, 161.0, 26.0, 24.0),
            });
            regions.push(SettingsHitRegion {
                target: SettingsHit::EditField(NumericField::DangerThreshold),
                rect: rect(320.0, 161.0, 46.0, 24.0),
            });
            regions.push(SettingsHitRegion {
                target: SettingsHit::IncDangerThreshold,
                rect: rect(366.0, 161.0, 26.0, 24.0),
            });

            regions.push(SettingsHitRegion {
                target: SettingsHit::PickColorText,
                rect: rect(248.0, 199.0, 144.0, 24.0),
            });

            regions.push(SettingsHitRegion {
                target: SettingsHit::PickFont,
                rect: rect(202.0, 237.0, 190.0, 24.0),
            });

            regions.push(SettingsHitRegion {
                target: SettingsHit::ToggleDropdown(OpenDropdown::LeftClick),
                rect: left_click_dd_rect(),
            });
            regions.push(SettingsHitRegion {
                target: SettingsHit::ToggleDropdown(OpenDropdown::MiddleClick),
                rect: middle_click_dd_rect(),
            });
        }
    }

    regions
}

pub fn focusable_targets(
    tab: SettingsTab,
    open_dropdown: Option<OpenDropdown>,
) -> Vec<SettingsHit> {
    match (tab, open_dropdown) {
        (SettingsTab::General, Some(OpenDropdown::Language)) => ALL_LANGUAGES
            .into_iter()
            .map(SettingsHit::SelectLanguage)
            .collect(),
        (SettingsTab::Tray, Some(OpenDropdown::LeftClick)) => vec![
            SettingsHit::SelectLeftClick(TrayClickAction::ShowFlyout),
            SettingsHit::SelectLeftClick(TrayClickAction::CleanMemory),
            SettingsHit::SelectLeftClick(TrayClickAction::None),
        ],
        (SettingsTab::Tray, Some(OpenDropdown::MiddleClick)) => vec![
            SettingsHit::SelectMiddleClick(TrayClickAction::ShowFlyout),
            SettingsHit::SelectMiddleClick(TrayClickAction::CleanMemory),
            SettingsHit::SelectMiddleClick(TrayClickAction::None),
        ],
        _ => {
            let mut list = vec![
                SettingsHit::BackToOverview,
                SettingsHit::Tab(SettingsTab::General),
                SettingsHit::Tab(SettingsTab::Cleaning),
                SettingsHit::Tab(SettingsTab::Tray),
            ];
            match tab {
                SettingsTab::General => list.extend([
                    SettingsHit::ToggleAutostart,
                    SettingsHit::ToggleStartMinimized,
                    SettingsHit::ToggleConfirmClean,
                    SettingsHit::ToggleSkipUac,
                    SettingsHit::ToggleDropdown(OpenDropdown::Language),
                ]),
                SettingsTab::Cleaning => list.extend([
                    SettingsHit::ToggleAreaWorkingSets,
                    SettingsHit::ToggleAreaSystemCache,
                    SettingsHit::ToggleAreaStandbyLow,
                    SettingsHit::ToggleAreaModifiedFile,
                    SettingsHit::ToggleAreaRegistryCache,
                    SettingsHit::ToggleAreaCombineLists,
                    SettingsHit::ToggleAreaStandby,
                    SettingsHit::ToggleAreaModifiedPage,
                    SettingsHit::ToggleAutoThreshold,
                    SettingsHit::EditField(NumericField::AutoThreshold),
                    SettingsHit::ToggleAutoInterval,
                    SettingsHit::EditField(NumericField::AutoInterval),
                ]),
                SettingsTab::Tray => list.extend([
                    SettingsHit::PickColorWarning,
                    SettingsHit::EditField(NumericField::WarnThreshold),
                    SettingsHit::PickColorDanger,
                    SettingsHit::EditField(NumericField::DangerThreshold),
                    SettingsHit::PickColorText,
                    SettingsHit::PickFont,
                    SettingsHit::ToggleDropdown(OpenDropdown::LeftClick),
                    SettingsHit::ToggleDropdown(OpenDropdown::MiddleClick),
                ]),
            }
            list.push(SettingsHit::ResetAll);
            list
        }
    }
}

pub fn focus_ring_rect(
    tab: SettingsTab,
    open_dropdown: Option<OpenDropdown>,
    target: SettingsHit,
) -> Option<D2D_RECT_F> {
    let hr = compute_settings_hit_regions(tab, open_dropdown)
        .into_iter()
        .find(|hr| hr.target == target)?;
    if matches!(target, SettingsHit::EditField(_)) {
        return Some(rect(hr.rect.left + 1.0, hr.rect.top, 44.0, 24.0));
    }
    Some(hr.rect)
}

pub fn settings_hit_test(
    tab: SettingsTab,
    open_dropdown: Option<OpenDropdown>,
    x_dip: f32,
    y_dip: f32,
) -> Option<SettingsHit> {
    compute_settings_hit_regions(tab, open_dropdown)
        .into_iter()
        .rev()
        .find(|hr| point_in_rect(x_dip, y_dip, &hr.rect))
        .map(|hr| hr.target)
}

struct Palette {
    clear_bg: D2D1_COLOR_F,
    card_bg: D2D1_COLOR_F,
    card_border: D2D1_COLOR_F,
    popup_bg: D2D1_COLOR_F,
    popup_border: D2D1_COLOR_F,
    text_primary: D2D1_COLOR_F,
    text_secondary: D2D1_COLOR_F,
    nav_active: D2D1_COLOR_F,
    nav_hover: D2D1_COLOR_F,
    btn_bg: D2D1_COLOR_F,
    btn_hover: D2D1_COLOR_F,
    switch_off: D2D1_COLOR_F,
    accent: D2D1_COLOR_F,
    divider: D2D1_COLOR_F,
}

impl Palette {
    fn for_theme(dark: bool, has_backdrop: bool) -> Self {
        if dark {
            Self {
                clear_bg: if has_backdrop {
                    rgba(24, 24, 28, 0.30)
                } else {
                    rgba(28, 28, 32, 0.98)
                },
                card_bg: rgba(255, 255, 255, 0.06),
                card_border: rgba(255, 255, 255, 0.09),
                popup_bg: rgba(42, 42, 48, 0.98),
                popup_border: rgba(255, 255, 255, 0.12),
                text_primary: rgba(255, 255, 255, 1.0),
                text_secondary: rgba(232, 236, 244, 0.80),
                nav_active: rgba(255, 255, 255, 0.13),
                nav_hover: rgba(255, 255, 255, 0.07),
                btn_bg: rgba(255, 255, 255, 0.09),
                btn_hover: rgba(255, 255, 255, 0.16),
                switch_off: rgba(255, 255, 255, 0.24),
                accent: rgba(96, 205, 255, 0.95),
                divider: rgba(255, 255, 255, 0.07),
            }
        } else {
            Self {
                clear_bg: if has_backdrop {
                    rgba(245, 247, 250, 0.38)
                } else {
                    rgba(243, 244, 248, 0.98)
                },
                card_bg: rgba(255, 255, 255, 0.56),
                card_border: rgba(0, 0, 0, 0.07),
                popup_bg: rgba(252, 252, 254, 0.99),
                popup_border: rgba(0, 0, 0, 0.09),
                text_primary: rgba(22, 24, 28, 0.96),
                text_secondary: rgba(72, 78, 88, 0.80),
                nav_active: rgba(0, 0, 0, 0.08),
                nav_hover: rgba(0, 0, 0, 0.045),
                btn_bg: rgba(0, 0, 0, 0.06),
                btn_hover: rgba(0, 0, 0, 0.12),
                switch_off: rgba(0, 0, 0, 0.24),
                accent: rgba(0, 103, 192, 0.96),
                divider: rgba(0, 0, 0, 0.06),
            }
        }
    }
}

pub fn paint_settings(
    ctx: &RenderContext,
    rt: &ID2D1HwndRenderTarget,
    state: &SettingsPaintState<'_>,
) -> windows::core::Result<()> {
    let lang = state.config.language;
    let s = strings_for(lang);
    let pal = Palette::for_theme(state.dark_mode, state.has_backdrop);

    unsafe {
        rt.SetAntialiasMode(D2D1_ANTIALIAS_MODE_PER_PRIMITIVE);
        rt.SetTextAntialiasMode(D2D1_TEXT_ANTIALIAS_MODE_GRAYSCALE);
        rt.SetTextRenderingParams(&ctx.text_rendering_params);
        rt.BeginDraw();
        rt.Clear(Some(&pal.clear_bg));

        let back_r = back_btn_rect();
        let back_bg = if state.hover == Some(SettingsHit::BackToOverview) {
            pal.btn_hover
        } else {
            pal.btn_bg
        };
        let back_brush = rt.CreateSolidColorBrush(&back_bg, None)?;
        rt.FillRoundedRectangle(
            &D2D1_ROUNDED_RECT {
                rect: back_r,
                radiusX: 8.0,
                radiusY: 8.0,
            },
            &back_brush,
        );
        let text_pri = rt.CreateSolidColorBrush(&pal.text_primary, None)?;
        draw_fluent_icon(ctx, rt, "\u{E72B}", 14.5, back_r, &text_pri)?;
        draw_text(
            ctx,
            rt,
            lang,
            s.btn_settings,
            DWRITE_FONT_WEIGHT_MEDIUM,
            17.0,
            rect(94.0, 12.0, 232.0, 32.0),
            &text_pri,
            DWRITE_TEXT_ALIGNMENT_CENTER,
            DWRITE_PARAGRAPH_ALIGNMENT_CENTER,
        )?;
        draw_button(
            ctx,
            rt,
            lang,
            &pal,
            reset_btn_rect(),
            s.btn_reset,
            state.hover == Some(SettingsHit::ResetAll),
        )?;

        draw_tab_bar(ctx, rt, lang, &pal, s, state)?;

        if let Some((from_tab, raw_t)) = state.tab_anim {
            let eased = 1.0 - (1.0 - raw_t).powi(3);
            let dir = if tab_index(state.tab) > tab_index(from_tab) {
                1.0
            } else {
                -1.0
            };
            let clip = rect(0.0, 88.0, SETTINGS_WIDTH_DIP, SETTINGS_HEIGHT_DIP - 88.0);
            let id = identity_matrix();
            let layer = rt.CreateLayer(None)?;

            let out_alpha = (1.0 - raw_t * 1.6).clamp(0.0, 1.0);
            if out_alpha > 0.01 {
                let out_params = D2D1_LAYER_PARAMETERS {
                    contentBounds: clip,
                    geometricMask: ManuallyDrop::new(None),
                    maskAntialiasMode: D2D1_ANTIALIAS_MODE_PER_PRIMITIVE,
                    maskTransform: id,
                    opacity: out_alpha,
                    opacityBrush: ManuallyDrop::new(None),
                    layerOptions: D2D1_LAYER_OPTIONS_NONE,
                };
                rt.PushLayer(&out_params, &layer);
                rt.SetTransform(&Matrix3x2 {
                    M31: -dir * 20.0 * eased,
                    ..id
                });
                draw_tab_content(ctx, rt, lang, &pal, s, state, from_tab)?;
                rt.SetTransform(&id);
                rt.PopLayer();
            }

            let in_params = D2D1_LAYER_PARAMETERS {
                contentBounds: clip,
                geometricMask: ManuallyDrop::new(None),
                maskAntialiasMode: D2D1_ANTIALIAS_MODE_PER_PRIMITIVE,
                maskTransform: id,
                opacity: eased,
                opacityBrush: ManuallyDrop::new(None),
                layerOptions: D2D1_LAYER_OPTIONS_NONE,
            };
            rt.PushLayer(&in_params, &layer);
            rt.SetTransform(&Matrix3x2 {
                M31: dir * 24.0 * (1.0 - eased),
                ..id
            });
            draw_tab_content(ctx, rt, lang, &pal, s, state, state.tab)?;
            rt.SetTransform(&id);
            rt.PopLayer();
        } else {
            draw_tab_content(ctx, rt, lang, &pal, s, state, state.tab)?;
        }

        if state.open_dropdown.is_none() && state.tab_anim.is_none() {
            if let Some(target) = state.focused {
                if let Some(r) = focus_ring_rect(state.tab, None, target) {
                    draw_focus_ring(rt, &pal, r)?;
                }
            }
        }

        if let Some((dd, progress)) = state.dropdown_anim {
            if progress > 0.01 {
                match (state.tab, dd) {
                    (SettingsTab::General, OpenDropdown::Language) => {
                        let items: Vec<(SettingsHit, &str, bool)> = ALL_LANGUAGES
                            .into_iter()
                            .map(|item_lang| {
                                (
                                    SettingsHit::SelectLanguage(item_lang),
                                    language_native_name(item_lang, s),
                                    state.config.language == item_lang,
                                )
                            })
                            .collect();
                        draw_dropdown_popup(
                            ctx,
                            rt,
                            lang,
                            &pal,
                            lang_dd_rect(),
                            &items,
                            state.hover,
                            progress,
                        )?;
                    }
                    (SettingsTab::Tray, OpenDropdown::LeftClick) => {
                        let cur = state.config.tray_left_click;
                        let items = [
                            (
                                SettingsHit::SelectLeftClick(TrayClickAction::ShowFlyout),
                                s.action_show_flyout,
                                cur == TrayClickAction::ShowFlyout,
                            ),
                            (
                                SettingsHit::SelectLeftClick(TrayClickAction::CleanMemory),
                                s.action_clean,
                                cur == TrayClickAction::CleanMemory,
                            ),
                            (
                                SettingsHit::SelectLeftClick(TrayClickAction::None),
                                s.action_none,
                                cur == TrayClickAction::None,
                            ),
                        ];
                        draw_dropdown_popup(
                            ctx,
                            rt,
                            lang,
                            &pal,
                            left_click_dd_rect(),
                            &items,
                            state.hover,
                            progress,
                        )?;
                    }
                    (SettingsTab::Tray, OpenDropdown::MiddleClick) => {
                        let cur = state.config.tray_middle_click;
                        let items = [
                            (
                                SettingsHit::SelectMiddleClick(TrayClickAction::ShowFlyout),
                                s.action_show_flyout,
                                cur == TrayClickAction::ShowFlyout,
                            ),
                            (
                                SettingsHit::SelectMiddleClick(TrayClickAction::CleanMemory),
                                s.action_clean,
                                cur == TrayClickAction::CleanMemory,
                            ),
                            (
                                SettingsHit::SelectMiddleClick(TrayClickAction::None),
                                s.action_none,
                                cur == TrayClickAction::None,
                            ),
                        ];
                        draw_dropdown_popup(
                            ctx,
                            rt,
                            lang,
                            &pal,
                            middle_click_dd_rect(),
                            &items,
                            state.hover,
                            progress,
                        )?;
                    }
                    _ => {}
                }
            }
        }

        if let Some(dd) = state.open_dropdown {
            let steady = state
                .dropdown_anim
                .is_none_or(|(anim_dd, p)| anim_dd == dd && p >= 0.99);
            if steady {
                if let Some(target) = state.focused {
                    if let Some(r) = focus_ring_rect(state.tab, state.open_dropdown, target) {
                        draw_focus_ring(rt, &pal, r)?;
                    }
                }
            }
        }

        rt.EndDraw(None, None)
    }
}

unsafe fn draw_tab_content(
    ctx: &RenderContext,
    rt: &ID2D1HwndRenderTarget,
    lang: Language,
    pal: &Palette,
    s: &Strings,
    state: &SettingsPaintState<'_>,
    tab: SettingsTab,
) -> windows::core::Result<()> {
    match tab {
        SettingsTab::General => draw_tab_general(ctx, rt, lang, pal, s, state),
        SettingsTab::Cleaning => draw_tab_cleaning(ctx, rt, lang, pal, s, state),
        SettingsTab::Tray => draw_tab_tray(ctx, rt, lang, pal, s, state),
    }
}

unsafe fn draw_tab_bar(
    ctx: &RenderContext,
    rt: &ID2D1HwndRenderTarget,
    lang: Language,
    pal: &Palette,
    s: &Strings,
    state: &SettingsPaintState<'_>,
) -> windows::core::Result<()> {
    draw_card(rt, pal, rect(14.0, 50.0, 392.0, 34.0))?;

    let items = [
        (SettingsTab::General, s.tab_general),
        (SettingsTab::Cleaning, s.tab_cleaning),
        (SettingsTab::Tray, s.tab_tray),
    ];
    let text_pri = rt.CreateSolidColorBrush(&pal.text_primary, None)?;
    let text_sec = rt.CreateSolidColorBrush(&pal.text_secondary, None)?;
    let active_brush = rt.CreateSolidColorBrush(&pal.nav_active, None)?;
    let hover_brush = rt.CreateSolidColorBrush(&pal.nav_hover, None)?;
    let accent_brush = rt.CreateSolidColorBrush(&pal.accent, None)?;

    let to_r = tab_pill_rect(tab_index(state.tab));
    let active_r = if let Some((from_tab, raw_t)) = state.tab_anim {
        let from_r = tab_pill_rect(tab_index(from_tab));
        let eased = 1.0 - (1.0 - raw_t).powi(3);
        let left = from_r.left + (to_r.left - from_r.left) * eased;
        rect(left, to_r.top, to_r.right - to_r.left, to_r.bottom - to_r.top)
    } else {
        to_r
    };

    rt.FillRoundedRectangle(
        &D2D1_ROUNDED_RECT {
            rect: active_r,
            radiusX: 6.0,
            radiusY: 6.0,
        },
        &active_brush,
    );
    rt.FillRoundedRectangle(
        &D2D1_ROUNDED_RECT {
            rect: rect(
                (active_r.left + active_r.right) * 0.5 - 14.0,
                active_r.bottom - 2.5,
                28.0,
                2.5,
            ),
            radiusX: 1.25,
            radiusY: 1.25,
        },
        &accent_brush,
    );

    for (i, (tab, label)) in items.into_iter().enumerate() {
        let r = tab_pill_rect(i);
        let active = state.tab == tab;
        let hovered = state.hover == Some(SettingsHit::Tab(tab));
        if !active && hovered {
            rt.FillRoundedRectangle(
                &D2D1_ROUNDED_RECT {
                    rect: r,
                    radiusX: 6.0,
                    radiusY: 6.0,
                },
                &hover_brush,
            );
        }
        draw_text(
            ctx,
            rt,
            lang,
            label,
            DWRITE_FONT_WEIGHT_NORMAL,
            14.0,
            r,
            if active { &text_pri } else { &text_sec },
            DWRITE_TEXT_ALIGNMENT_CENTER,
            DWRITE_PARAGRAPH_ALIGNMENT_CENTER,
        )?;
    }
    Ok(())
}

unsafe fn draw_tab_general(
    ctx: &RenderContext,
    rt: &ID2D1HwndRenderTarget,
    lang: Language,
    pal: &Palette,
    s: &Strings,
    state: &SettingsPaintState<'_>,
) -> windows::core::Result<()> {
    let cfg = state.config;
    draw_section_label(ctx, rt, lang, pal, s.grp_options, 18.0, 94.0)?;
    draw_card(rt, pal, rect(14.0, 116.0, 392.0, 174.0))?;

    draw_toggle_row(
        ctx,
        rt,
        lang,
        pal,
        rect(14.0, 116.0, 392.0, 40.0),
        s.opt_autostart,
        None,
        cfg.start_with_windows,
        state.hover == Some(SettingsHit::ToggleAutostart),
        true,
    )?;
    draw_toggle_row(
        ctx,
        rt,
        lang,
        pal,
        rect(14.0, 156.0, 392.0, 40.0),
        s.opt_start_minimized,
        None,
        cfg.start_minimized,
        state.hover == Some(SettingsHit::ToggleStartMinimized),
        true,
    )?;
    draw_toggle_row(
        ctx,
        rt,
        lang,
        pal,
        rect(14.0, 196.0, 392.0, 40.0),
        s.opt_confirm_clean,
        None,
        cfg.confirm_before_clean,
        state.hover == Some(SettingsHit::ToggleConfirmClean),
        true,
    )?;
    draw_toggle_row(
        ctx,
        rt,
        lang,
        pal,
        rect(14.0, 236.0, 392.0, 54.0),
        s.opt_skip_uac,
        Some(s.opt_skip_uac_hint),
        cfg.skip_uac,
        state.hover == Some(SettingsHit::ToggleSkipUac),
        false,
    )?;

    draw_section_label(ctx, rt, lang, pal, s.grp_language, 18.0, 304.0)?;
    draw_card(rt, pal, rect(14.0, 326.0, 392.0, 48.0))?;
    let text_pri = rt.CreateSolidColorBrush(&pal.text_primary, None)?;
    draw_text(
        ctx,
        rt,
        lang,
        s.opt_select_language,
        DWRITE_FONT_WEIGHT_NORMAL,
        14.0,
        rect(28.0, 326.0, 200.0, 48.0),
        &text_pri,
        DWRITE_TEXT_ALIGNMENT_LEADING,
        DWRITE_PARAGRAPH_ALIGNMENT_CENTER,
    )?;

    let lang_label = language_native_name(cfg.language, s);
    draw_dropdown_trigger(
        ctx,
        rt,
        lang,
        pal,
        lang_dd_rect(),
        lang_label,
        state.hover == Some(SettingsHit::ToggleDropdown(OpenDropdown::Language)),
        state.open_dropdown == Some(OpenDropdown::Language),
    )?;
    Ok(())
}

unsafe fn draw_tab_cleaning(
    ctx: &RenderContext,
    rt: &ID2D1HwndRenderTarget,
    lang: Language,
    pal: &Palette,
    s: &Strings,
    state: &SettingsPaintState<'_>,
) -> windows::core::Result<()> {
    let cfg = state.config;
    let m = &cfg.clean_mask;
    draw_section_label(ctx, rt, lang, pal, s.grp_clean_areas, 18.0, 94.0)?;
    draw_card(rt, pal, rect(14.0, 116.0, 392.0, 224.0))?;

    let areas = [
        (SettingsHit::ToggleAreaWorkingSets, s.area_working_set, m.working_sets),
        (SettingsHit::ToggleAreaSystemCache, s.area_system_cache, m.system_file_cache),
        (SettingsHit::ToggleAreaStandbyLow, s.area_standby_low, m.standby_list_low),
        (SettingsHit::ToggleAreaModifiedFile, s.area_modified_file, m.modified_file_cache),
        (SettingsHit::ToggleAreaRegistryCache, s.area_registry_cache, m.registry_cache),
        (SettingsHit::ToggleAreaCombineLists, s.area_combine_lists, m.combine_memory_lists),
        (SettingsHit::ToggleAreaStandby, s.area_standby, m.standby_list),
        (SettingsHit::ToggleAreaModifiedPage, s.area_modified_page, m.modified_page_list),
    ];
    for (i, (hit, label, on)) in areas.into_iter().enumerate() {
        draw_checkbox_row(
            ctx,
            rt,
            lang,
            pal,
            rect(14.0, 116.0 + (i as f32) * 28.0, 392.0, 28.0),
            label,
            14.0,
            on,
            state.hover == Some(hit),
            i < areas.len() - 1,
        )?;
    }

    draw_section_label(ctx, rt, lang, pal, s.grp_auto_manage, 18.0, 352.0)?;
    draw_card(rt, pal, rect(14.0, 374.0, 392.0, 82.0))?;

    draw_checkbox_row(
        ctx,
        rt,
        lang,
        pal,
        rect(14.0, 374.0, 272.0, 41.0),
        s.opt_auto_threshold,
        14.0,
        cfg.auto_clean_enabled,
        state.hover == Some(SettingsHit::ToggleAutoThreshold),
        false,
    )?;
    draw_editable_stepper(
        ctx,
        rt,
        lang,
        pal,
        294.0,
        383.0,
        NumericField::AutoThreshold,
        &format!("{}%", cfg.auto_clean_percent),
        state,
        SettingsHit::DecAutoThreshold,
        SettingsHit::IncAutoThreshold,
    )?;

    let div_brush = rt.CreateSolidColorBrush(&pal.divider, None)?;
    rt.DrawLine(
        D2D_POINT_2F { x: 28.0, y: 415.0 },
        D2D_POINT_2F { x: 392.0, y: 415.0 },
        &div_brush,
        1.0,
        None,
    );

    draw_checkbox_row(
        ctx,
        rt,
        lang,
        pal,
        rect(14.0, 415.0, 272.0, 41.0),
        s.opt_auto_interval,
        14.0,
        cfg.auto_clean_interval_enabled,
        state.hover == Some(SettingsHit::ToggleAutoInterval),
        false,
    )?;
    draw_editable_stepper(
        ctx,
        rt,
        lang,
        pal,
        294.0,
        424.0,
        NumericField::AutoInterval,
        &format!("{}m", cfg.auto_clean_interval_min),
        state,
        SettingsHit::DecAutoInterval,
        SettingsHit::IncAutoInterval,
    )?;
    Ok(())
}

unsafe fn draw_tab_tray(
    ctx: &RenderContext,
    rt: &ID2D1HwndRenderTarget,
    lang: Language,
    pal: &Palette,
    s: &Strings,
    state: &SettingsPaintState<'_>,
) -> windows::core::Result<()> {
    let cfg = state.config;
    let text_pri = rt.CreateSolidColorBrush(&pal.text_primary, None)?;
    let div_brush = rt.CreateSolidColorBrush(&pal.divider, None)?;

    draw_section_label(ctx, rt, lang, pal, s.grp_threshold_and_color, 18.0, 94.0)?;
    draw_card(rt, pal, rect(14.0, 116.0, 392.0, 152.0))?;

    draw_text(
        ctx,
        rt,
        lang,
        s.opt_warn_threshold,
        DWRITE_FONT_WEIGHT_NORMAL,
        14.0,
        rect(28.0, 116.0, 212.0, 38.0),
        &text_pri,
        DWRITE_TEXT_ALIGNMENT_LEADING,
        DWRITE_PARAGRAPH_ALIGNMENT_CENTER,
    )?;
    draw_color_chip(
        rt,
        pal,
        rect(248.0, 123.0, 36.0, 24.0),
        cfg.color_warning,
        state.hover == Some(SettingsHit::PickColorWarning),
    )?;
    draw_editable_stepper(
        ctx,
        rt,
        lang,
        pal,
        294.0,
        123.0,
        NumericField::WarnThreshold,
        &format!("{}%", cfg.warning_percent),
        state,
        SettingsHit::DecWarnThreshold,
        SettingsHit::IncWarnThreshold,
    )?;
    rt.DrawLine(
        D2D_POINT_2F { x: 28.0, y: 154.0 },
        D2D_POINT_2F { x: 392.0, y: 154.0 },
        &div_brush,
        1.0,
        None,
    );

    draw_text(
        ctx,
        rt,
        lang,
        s.opt_danger_threshold,
        DWRITE_FONT_WEIGHT_NORMAL,
        14.0,
        rect(28.0, 154.0, 212.0, 38.0),
        &text_pri,
        DWRITE_TEXT_ALIGNMENT_LEADING,
        DWRITE_PARAGRAPH_ALIGNMENT_CENTER,
    )?;
    draw_color_chip(
        rt,
        pal,
        rect(248.0, 161.0, 36.0, 24.0),
        cfg.color_danger,
        state.hover == Some(SettingsHit::PickColorDanger),
    )?;
    draw_editable_stepper(
        ctx,
        rt,
        lang,
        pal,
        294.0,
        161.0,
        NumericField::DangerThreshold,
        &format!("{}%", cfg.danger_percent),
        state,
        SettingsHit::DecDangerThreshold,
        SettingsHit::IncDangerThreshold,
    )?;
    rt.DrawLine(
        D2D_POINT_2F { x: 28.0, y: 192.0 },
        D2D_POINT_2F { x: 392.0, y: 192.0 },
        &div_brush,
        1.0,
        None,
    );

    draw_text(
        ctx,
        rt,
        lang,
        s.color_text,
        DWRITE_FONT_WEIGHT_NORMAL,
        14.0,
        rect(28.0, 192.0, 212.0, 38.0),
        &text_pri,
        DWRITE_TEXT_ALIGNMENT_LEADING,
        DWRITE_PARAGRAPH_ALIGNMENT_CENTER,
    )?;
    let text_pill = rect(248.0, 199.0, 144.0, 24.0);
    let tp_bg = if state.hover == Some(SettingsHit::PickColorText) {
        pal.btn_hover
    } else {
        pal.btn_bg
    };
    let tp_brush = rt.CreateSolidColorBrush(&tp_bg, None)?;
    rt.FillRoundedRectangle(
        &D2D1_ROUNDED_RECT {
            rect: text_pill,
            radiusX: 6.0,
            radiusY: 6.0,
        },
        &tp_brush,
    );
    let is_auto = cfg.color_text == COLOR_TEXT_AUTO;
    let dot_col = if is_auto {
        if state.dark_mode {
            rgba(255, 255, 255, 0.92)
        } else {
            rgba(28, 28, 32, 0.92)
        }
    } else {
        rgb_hex(cfg.color_text, 1.0)
    };
    let dot_brush = rt.CreateSolidColorBrush(&dot_col, None)?;
    rt.FillRoundedRectangle(
        &D2D1_ROUNDED_RECT {
            rect: rect(text_pill.left + 8.0, text_pill.top + 5.0, 22.0, 14.0),
            radiusX: 4.0,
            radiusY: 4.0,
        },
        &dot_brush,
    );
    let hex_text = if is_auto {
        s.color_text_auto.to_string()
    } else {
        format!("#{:06X}", cfg.color_text & 0x00FF_FFFF)
    };
    draw_text(
        ctx,
        rt,
        lang,
        &hex_text,
        DWRITE_FONT_WEIGHT_NORMAL,
        13.0,
        rect(
            text_pill.left + 36.0,
            text_pill.top,
            text_pill.right - text_pill.left - 42.0,
            24.0,
        ),
        &text_pri,
        DWRITE_TEXT_ALIGNMENT_CENTER,
        DWRITE_PARAGRAPH_ALIGNMENT_CENTER,
    )?;
    rt.DrawLine(
        D2D_POINT_2F { x: 28.0, y: 230.0 },
        D2D_POINT_2F { x: 392.0, y: 230.0 },
        &div_brush,
        1.0,
        None,
    );

    draw_text(
        ctx,
        rt,
        lang,
        s.opt_font,
        DWRITE_FONT_WEIGHT_NORMAL,
        14.0,
        rect(28.0, 230.0, 166.0, 38.0),
        &text_pri,
        DWRITE_TEXT_ALIGNMENT_LEADING,
        DWRITE_PARAGRAPH_ALIGNMENT_CENTER,
    )?;
    let font_desc = format!(
        "{}, {}px, {}",
        cfg.tray_font, cfg.tray_font_size, cfg.tray_font_weight
    );
    draw_button(
        ctx,
        rt,
        lang,
        pal,
        rect(202.0, 237.0, 190.0, 24.0),
        &font_desc,
        state.hover == Some(SettingsHit::PickFont),
    )?;

    draw_section_label(ctx, rt, lang, pal, s.grp_mouse_control, 18.0, 280.0)?;
    draw_card(rt, pal, rect(14.0, 302.0, 392.0, 80.0))?;
    let action_label = |a: TrayClickAction| match a {
        TrayClickAction::ShowFlyout => s.action_show_flyout,
        TrayClickAction::CleanMemory => s.action_clean,
        TrayClickAction::None => s.action_none,
    };
    draw_text(
        ctx,
        rt,
        lang,
        s.opt_left_click,
        DWRITE_FONT_WEIGHT_NORMAL,
        14.0,
        rect(28.0, 302.0, 212.0, 40.0),
        &text_pri,
        DWRITE_TEXT_ALIGNMENT_LEADING,
        DWRITE_PARAGRAPH_ALIGNMENT_CENTER,
    )?;
    draw_dropdown_trigger(
        ctx,
        rt,
        lang,
        pal,
        left_click_dd_rect(),
        action_label(cfg.tray_left_click),
        state.hover == Some(SettingsHit::ToggleDropdown(OpenDropdown::LeftClick)),
        state.open_dropdown == Some(OpenDropdown::LeftClick),
    )?;
    rt.DrawLine(
        D2D_POINT_2F { x: 28.0, y: 342.0 },
        D2D_POINT_2F { x: 392.0, y: 342.0 },
        &div_brush,
        1.0,
        None,
    );
    draw_text(
        ctx,
        rt,
        lang,
        s.opt_middle_click,
        DWRITE_FONT_WEIGHT_NORMAL,
        14.0,
        rect(28.0, 342.0, 212.0, 40.0),
        &text_pri,
        DWRITE_TEXT_ALIGNMENT_LEADING,
        DWRITE_PARAGRAPH_ALIGNMENT_CENTER,
    )?;
    draw_dropdown_trigger(
        ctx,
        rt,
        lang,
        pal,
        middle_click_dd_rect(),
        action_label(cfg.tray_middle_click),
        state.hover == Some(SettingsHit::ToggleDropdown(OpenDropdown::MiddleClick)),
        state.open_dropdown == Some(OpenDropdown::MiddleClick),
    )?;
    Ok(())
}

#[allow(clippy::too_many_arguments)]
unsafe fn draw_dropdown_trigger(
    ctx: &RenderContext,
    rt: &ID2D1HwndRenderTarget,
    lang: Language,
    pal: &Palette,
    dd_rect: D2D_RECT_F,
    label: &str,
    hovered: bool,
    is_open: bool,
) -> windows::core::Result<()> {
    let text_pri = rt.CreateSolidColorBrush(&pal.text_primary, None)?;
    let dd_bg = if hovered || is_open {
        pal.btn_hover
    } else {
        pal.btn_bg
    };
    let dd_brush = rt.CreateSolidColorBrush(&dd_bg, None)?;
    let dd_rr = D2D1_ROUNDED_RECT {
        rect: dd_rect,
        radiusX: 6.0,
        radiusY: 6.0,
    };
    rt.FillRoundedRectangle(&dd_rr, &dd_brush);
    let border_col = if is_open { pal.accent } else { pal.card_border };
    let border_brush = rt.CreateSolidColorBrush(&border_col, None)?;
    rt.DrawRoundedRectangle(&dd_rr, &border_brush, 1.0, None);

    draw_text(
        ctx,
        rt,
        lang,
        label,
        DWRITE_FONT_WEIGHT_NORMAL,
        13.5,
        rect(
            dd_rect.left + 10.0,
            dd_rect.top,
            dd_rect.right - dd_rect.left - 30.0,
            dd_rect.bottom - dd_rect.top,
        ),
        &text_pri,
        DWRITE_TEXT_ALIGNMENT_LEADING,
        DWRITE_PARAGRAPH_ALIGNMENT_CENTER,
    )?;

    let cx = dd_rect.right - 14.0;
    let cy = (dd_rect.top + dd_rect.bottom) * 0.5;
    let chev_brush = rt.CreateSolidColorBrush(&pal.text_secondary, None)?;
    if is_open {
        rt.DrawLine(
            D2D_POINT_2F { x: cx - 4.0, y: cy + 2.0 },
            D2D_POINT_2F { x: cx, y: cy - 2.0 },
            &chev_brush,
            1.4,
            None,
        );
        rt.DrawLine(
            D2D_POINT_2F { x: cx, y: cy - 2.0 },
            D2D_POINT_2F { x: cx + 4.0, y: cy + 2.0 },
            &chev_brush,
            1.4,
            None,
        );
    } else {
        rt.DrawLine(
            D2D_POINT_2F { x: cx - 4.0, y: cy - 2.0 },
            D2D_POINT_2F { x: cx, y: cy + 2.0 },
            &chev_brush,
            1.4,
            None,
        );
        rt.DrawLine(
            D2D_POINT_2F { x: cx, y: cy + 2.0 },
            D2D_POINT_2F { x: cx + 4.0, y: cy - 2.0 },
            &chev_brush,
            1.4,
            None,
        );
    }
    Ok(())
}

#[allow(clippy::too_many_arguments)]
unsafe fn draw_dropdown_popup(
    ctx: &RenderContext,
    rt: &ID2D1HwndRenderTarget,
    lang: Language,
    pal: &Palette,
    trigger: D2D_RECT_F,
    items: &[(SettingsHit, &str, bool)],
    hover: Option<SettingsHit>,
    progress: f32,
) -> windows::core::Result<()> {
    let (menu_r, opens_upward) = dropdown_popup_rect(trigger, items.len());
    if progress >= 0.999 {
        return draw_dropdown_popup_body(ctx, rt, lang, pal, trigger, menu_r, items, hover);
    }
    let full_h = menu_r.bottom - menu_r.top;
    let cur_h = full_h * (0.35 + 0.65 * progress);
    let (anim_top, dy) = if opens_upward {
        let dy = 8.0 * (1.0 - progress);
        (menu_r.bottom - cur_h + dy, dy)
    } else {
        let dy = -8.0 * (1.0 - progress);
        (menu_r.top + dy, dy)
    };
    let anim_r = rect(menu_r.left, anim_top, menu_r.right - menu_r.left, cur_h);
    let id = identity_matrix();
    let layer = rt.CreateLayer(None)?;
    let params = D2D1_LAYER_PARAMETERS {
        contentBounds: anim_r,
        geometricMask: ManuallyDrop::new(None),
        maskAntialiasMode: D2D1_ANTIALIAS_MODE_PER_PRIMITIVE,
        maskTransform: id,
        opacity: progress.clamp(0.0, 1.0),
        opacityBrush: ManuallyDrop::new(None),
        layerOptions: D2D1_LAYER_OPTIONS_NONE,
    };
    rt.PushLayer(&params, &layer);
    let anim_rr = D2D1_ROUNDED_RECT {
        rect: anim_r,
        radiusX: 8.0,
        radiusY: 8.0,
    };
    let bg = rt.CreateSolidColorBrush(&pal.popup_bg, None)?;
    rt.FillRoundedRectangle(&anim_rr, &bg);
    let border = rt.CreateSolidColorBrush(&pal.popup_border, None)?;
    rt.DrawRoundedRectangle(&anim_rr, &border, 1.0, None);
    rt.SetTransform(&Matrix3x2 { M32: dy, ..id });
    draw_dropdown_items(ctx, rt, lang, pal, trigger, items, hover)?;
    rt.SetTransform(&id);
    rt.PopLayer();
    Ok(())
}

#[allow(clippy::too_many_arguments)]
unsafe fn draw_dropdown_popup_body(
    ctx: &RenderContext,
    rt: &ID2D1HwndRenderTarget,
    lang: Language,
    pal: &Palette,
    trigger: D2D_RECT_F,
    menu_r: D2D_RECT_F,
    items: &[(SettingsHit, &str, bool)],
    hover: Option<SettingsHit>,
) -> windows::core::Result<()> {
    let menu_rr = D2D1_ROUNDED_RECT {
        rect: menu_r,
        radiusX: 8.0,
        radiusY: 8.0,
    };
    let bg = rt.CreateSolidColorBrush(&pal.popup_bg, None)?;
    rt.FillRoundedRectangle(&menu_rr, &bg);
    let border = rt.CreateSolidColorBrush(&pal.popup_border, None)?;
    rt.DrawRoundedRectangle(&menu_rr, &border, 1.0, None);
    draw_dropdown_items(ctx, rt, lang, pal, trigger, items, hover)
}

#[allow(clippy::too_many_arguments)]
unsafe fn draw_dropdown_items(
    ctx: &RenderContext,
    rt: &ID2D1HwndRenderTarget,
    lang: Language,
    pal: &Palette,
    trigger: D2D_RECT_F,
    items: &[(SettingsHit, &str, bool)],
    hover: Option<SettingsHit>,
) -> windows::core::Result<()> {
    let text_pri = rt.CreateSolidColorBrush(&pal.text_primary, None)?;
    let hover_b = rt.CreateSolidColorBrush(&pal.nav_active, None)?;
    let accent_b = rt.CreateSolidColorBrush(&pal.accent, None)?;

    let count = items.len();
    let item_h = dropdown_item_height(count);
    for (i, &(hit, label, selected)) in items.iter().enumerate() {
        let ir = dropdown_item_rect(trigger, i, count);
        let hovered = hover == Some(hit);
        if hovered || selected {
            rt.FillRoundedRectangle(
                &D2D1_ROUNDED_RECT {
                    rect: rect(ir.left, ir.top + 2.0, ir.right - ir.left, item_h - 4.0),
                    radiusX: 5.0,
                    radiusY: 5.0,
                },
                &hover_b,
            );
        }
        if selected {
            rt.FillRoundedRectangle(
                &D2D1_ROUNDED_RECT {
                    rect: rect(ir.left + 2.0, ir.top + 6.0, 3.0, item_h - 12.0),
                    radiusX: 1.5,
                    radiusY: 1.5,
                },
                &accent_b,
            );
        }
        draw_text(
            ctx,
            rt,
            lang,
            label,
            DWRITE_FONT_WEIGHT_NORMAL,
            13.5,
            rect(ir.left + 12.0, ir.top, (ir.right - ir.left) - 18.0, item_h),
            &text_pri,
            DWRITE_TEXT_ALIGNMENT_LEADING,
            DWRITE_PARAGRAPH_ALIGNMENT_CENTER,
        )?;
    }
    Ok(())
}

unsafe fn draw_color_chip(
    rt: &ID2D1HwndRenderTarget,
    pal: &Palette,
    r: D2D_RECT_F,
    rgb: u32,
    hovered: bool,
) -> windows::core::Result<()> {
    let rr = D2D1_ROUNDED_RECT {
        rect: r,
        radiusX: 5.0,
        radiusY: 5.0,
    };
    let fill = rt.CreateSolidColorBrush(&rgb_hex(rgb, 1.0), None)?;
    rt.FillRoundedRectangle(&rr, &fill);
    let border_col = if hovered { pal.accent } else { pal.card_border };
    let border = rt.CreateSolidColorBrush(&border_col, None)?;
    rt.DrawRoundedRectangle(&rr, &border, if hovered { 1.5 } else { 1.0 }, None);
    Ok(())
}

unsafe fn draw_section_label(
    ctx: &RenderContext,
    rt: &ID2D1HwndRenderTarget,
    lang: Language,
    pal: &Palette,
    text: &str,
    x: f32,
    y: f32,
) -> windows::core::Result<()> {
    let brush = rt.CreateSolidColorBrush(&pal.text_secondary, None)?;
    draw_text(
        ctx,
        rt,
        lang,
        text,
        DWRITE_FONT_WEIGHT_MEDIUM,
        13.0,
        rect(x, y, 384.0, 18.0),
        &brush,
        DWRITE_TEXT_ALIGNMENT_LEADING,
        DWRITE_PARAGRAPH_ALIGNMENT_CENTER,
    )
}

unsafe fn draw_card(
    rt: &ID2D1HwndRenderTarget,
    pal: &Palette,
    r: D2D_RECT_F,
) -> windows::core::Result<()> {
    let rr = D2D1_ROUNDED_RECT {
        rect: r,
        radiusX: 8.0,
        radiusY: 8.0,
    };
    let bg = rt.CreateSolidColorBrush(&pal.card_bg, None)?;
    rt.FillRoundedRectangle(&rr, &bg);
    let border = rt.CreateSolidColorBrush(&pal.card_border, None)?;
    rt.DrawRoundedRectangle(&rr, &border, 1.0, None);
    Ok(())
}

#[allow(clippy::too_many_arguments)]
unsafe fn draw_toggle_row(
    ctx: &RenderContext,
    rt: &ID2D1HwndRenderTarget,
    lang: Language,
    pal: &Palette,
    r: D2D_RECT_F,
    label: &str,
    subtitle: Option<&str>,
    on: bool,
    hovered: bool,
    divider: bool,
) -> windows::core::Result<()> {
    let sw_x = r.right - 50.0;
    let sw_y = (r.top + r.bottom) * 0.5 - 9.0;
    if hovered {
        let hb = rt.CreateSolidColorBrush(&pal.nav_hover, None)?;
        rt.FillRoundedRectangle(
            &D2D1_ROUNDED_RECT {
                rect: rect(sw_x - 5.0, sw_y - 4.0, 46.0, 26.0),
                radiusX: 12.0,
                radiusY: 12.0,
            },
            &hb,
        );
    }
    let text_pri = rt.CreateSolidColorBrush(&pal.text_primary, None)?;
    if let Some(sub) = subtitle {
        draw_text(
            ctx,
            rt,
            lang,
            label,
            DWRITE_FONT_WEIGHT_NORMAL,
            14.0,
            rect(r.left + 14.0, r.top + 8.0, r.right - r.left - 70.0, 20.0),
            &text_pri,
            DWRITE_TEXT_ALIGNMENT_LEADING,
            DWRITE_PARAGRAPH_ALIGNMENT_CENTER,
        )?;
        let text_sec = rt.CreateSolidColorBrush(&pal.text_secondary, None)?;
        draw_text(
            ctx,
            rt,
            lang,
            sub,
            DWRITE_FONT_WEIGHT_NORMAL,
            12.0,
            rect(r.left + 14.0, r.top + 29.0, r.right - r.left - 70.0, 18.0),
            &text_sec,
            DWRITE_TEXT_ALIGNMENT_LEADING,
            DWRITE_PARAGRAPH_ALIGNMENT_CENTER,
        )?;
    } else {
        draw_text(
            ctx,
            rt,
            lang,
            label,
            DWRITE_FONT_WEIGHT_NORMAL,
            14.0,
            rect(r.left + 14.0, r.top, r.right - r.left - 70.0, r.bottom - r.top),
            &text_pri,
            DWRITE_TEXT_ALIGNMENT_LEADING,
            DWRITE_PARAGRAPH_ALIGNMENT_CENTER,
        )?;
    }

    let bg_brush = rt.CreateSolidColorBrush(&if on { pal.accent } else { pal.switch_off }, None)?;
    rt.FillRoundedRectangle(
        &D2D1_ROUNDED_RECT {
            rect: rect(sw_x, sw_y, 36.0, 18.0),
            radiusX: 9.0,
            radiusY: 9.0,
        },
        &bg_brush,
    );
    let thumb_brush = rt.CreateSolidColorBrush(&rgba(255, 255, 255, 0.96), None)?;
    rt.FillEllipse(
        &D2D1_ELLIPSE {
            point: D2D_POINT_2F {
                x: if on { sw_x + 27.0 } else { sw_x + 9.0 },
                y: sw_y + 9.0,
            },
            radiusX: 6.5,
            radiusY: 6.5,
        },
        &thumb_brush,
    );
    if divider {
        let div = rt.CreateSolidColorBrush(&pal.divider, None)?;
        rt.DrawLine(
            D2D_POINT_2F { x: r.left + 14.0, y: r.bottom },
            D2D_POINT_2F { x: r.right - 14.0, y: r.bottom },
            &div,
            1.0,
            None,
        );
    }
    Ok(())
}

#[allow(clippy::too_many_arguments)]
unsafe fn draw_checkbox_row(
    ctx: &RenderContext,
    rt: &ID2D1HwndRenderTarget,
    lang: Language,
    pal: &Palette,
    r: D2D_RECT_F,
    label: &str,
    font_size: f32,
    checked: bool,
    hovered: bool,
    divider: bool,
) -> windows::core::Result<()> {
    let box_x = r.left + 14.0;
    let box_y = (r.top + r.bottom) * 0.5 - 7.5;
    if hovered {
        let hb = rt.CreateSolidColorBrush(&pal.nav_hover, None)?;
        rt.FillRoundedRectangle(
            &D2D1_ROUNDED_RECT {
                rect: rect(box_x - 4.0, box_y - 4.0, 23.0, 23.0),
                radiusX: 6.0,
                radiusY: 6.0,
            },
            &hb,
        );
    }
    let box_r = D2D1_ROUNDED_RECT {
        rect: rect(box_x, box_y, 15.0, 15.0),
        radiusX: 3.5,
        radiusY: 3.5,
    };
    if checked {
        let fill = rt.CreateSolidColorBrush(&pal.accent, None)?;
        rt.FillRoundedRectangle(&box_r, &fill);
        let tick = rt.CreateSolidColorBrush(&rgba(16, 20, 26, 0.96), None)?;
        rt.DrawLine(
            D2D_POINT_2F { x: box_x + 3.5, y: box_y + 7.6 },
            D2D_POINT_2F { x: box_x + 6.4, y: box_y + 10.6 },
            &tick,
            1.8,
            None,
        );
        rt.DrawLine(
            D2D_POINT_2F { x: box_x + 6.4, y: box_y + 10.6 },
            D2D_POINT_2F { x: box_x + 11.6, y: box_y + 4.6 },
            &tick,
            1.8,
            None,
        );
    } else {
        let border = rt.CreateSolidColorBrush(&pal.switch_off, None)?;
        rt.DrawRoundedRectangle(&box_r, &border, 1.3, None);
    }
    let text_pri = rt.CreateSolidColorBrush(&pal.text_primary, None)?;
    draw_text(
        ctx,
        rt,
        lang,
        label,
        DWRITE_FONT_WEIGHT_NORMAL,
        font_size,
        rect(box_x + 24.0, r.top, r.right - box_x - 32.0, r.bottom - r.top),
        &text_pri,
        DWRITE_TEXT_ALIGNMENT_LEADING,
        DWRITE_PARAGRAPH_ALIGNMENT_CENTER,
    )?;
    if divider {
        let div = rt.CreateSolidColorBrush(&pal.divider, None)?;
        rt.DrawLine(
            D2D_POINT_2F { x: r.left + 14.0, y: r.bottom },
            D2D_POINT_2F { x: r.right - 14.0, y: r.bottom },
            &div,
            1.0,
            None,
        );
    }
    Ok(())
}

#[allow(clippy::too_many_arguments)]
unsafe fn draw_editable_stepper(
    ctx: &RenderContext,
    rt: &ID2D1HwndRenderTarget,
    lang: Language,
    pal: &Palette,
    x: f32,
    y: f32,
    field: NumericField,
    display_value: &str,
    state: &SettingsPaintState<'_>,
    dec_hit: SettingsHit,
    inc_hit: SettingsHit,
) -> windows::core::Result<()> {
    let is_editing = state.editing_field == Some(field);
    let is_hovered = state.hover == Some(SettingsHit::EditField(field));

    let outer = rect(x, y, 98.0, 24.0);
    let outer_rr = D2D1_ROUNDED_RECT {
        rect: outer,
        radiusX: 6.0,
        radiusY: 6.0,
    };
    let bg_brush = rt.CreateSolidColorBrush(&pal.btn_bg, None)?;
    rt.FillRoundedRectangle(&outer_rr, &bg_brush);

    let dec_r = rect(x + 1.0, y + 1.0, 25.0, 22.0);
    let mid_r = rect(x + 27.0, y + 1.0, 44.0, 22.0);
    let inc_r = rect(x + 73.0, y + 1.0, 24.0, 22.0);

    let hover_brush = rt.CreateSolidColorBrush(&pal.btn_hover, None)?;
    if state.hover == Some(dec_hit) {
        rt.FillRoundedRectangle(
            &D2D1_ROUNDED_RECT {
                rect: dec_r,
                radiusX: 5.0,
                radiusY: 5.0,
            },
            &hover_brush,
        );
    }
    if is_editing || is_hovered {
        let mid_brush = rt.CreateSolidColorBrush(&pal.nav_hover, None)?;
        rt.FillRectangle(&mid_r, &mid_brush);
    }
    if state.hover == Some(inc_hit) {
        rt.FillRoundedRectangle(
            &D2D1_ROUNDED_RECT {
                rect: inc_r,
                radiusX: 5.0,
                radiusY: 5.0,
            },
            &hover_brush,
        );
    }

    let div_brush = rt.CreateSolidColorBrush(&pal.divider, None)?;
    rt.DrawLine(
        D2D_POINT_2F { x: x + 26.0, y: y + 5.0 },
        D2D_POINT_2F { x: x + 26.0, y: y + 19.0 },
        &div_brush,
        1.0,
        None,
    );
    rt.DrawLine(
        D2D_POINT_2F { x: x + 72.0, y: y + 5.0 },
        D2D_POINT_2F { x: x + 72.0, y: y + 19.0 },
        &div_brush,
        1.0,
        None,
    );

    if is_editing && state.edit_select_all && !state.edit_buffer.is_empty() {
        let sel_brush = rt.CreateSolidColorBrush(
            &D2D1_COLOR_F {
                r: pal.accent.r,
                g: pal.accent.g,
                b: pal.accent.b,
                a: 0.28,
            },
            None,
        )?;
        rt.FillRoundedRectangle(
            &D2D1_ROUNDED_RECT {
                rect: rect(mid_r.left + 5.0, mid_r.top + 2.0, 34.0, 18.0),
                radiusX: 3.0,
                radiusY: 3.0,
            },
            &sel_brush,
        );
    }

    let border_col = if is_editing {
        pal.accent
    } else {
        pal.card_border
    };
    let border_brush = rt.CreateSolidColorBrush(&border_col, None)?;
    rt.DrawRoundedRectangle(&outer_rr, &border_brush, if is_editing { 1.4 } else { 1.0 }, None);

    let text_pri = rt.CreateSolidColorBrush(&pal.text_primary, None)?;
    draw_text(
        ctx,
        rt,
        lang,
        "−",
        DWRITE_FONT_WEIGHT_NORMAL,
        13.0,
        dec_r,
        &text_pri,
        DWRITE_TEXT_ALIGNMENT_CENTER,
        DWRITE_PARAGRAPH_ALIGNMENT_CENTER,
    )?;

    let shown = if is_editing {
        if state.edit_select_all {
            state.edit_buffer.to_string()
        } else {
            format!("{}|", state.edit_buffer)
        }
    } else {
        display_value.to_string()
    };
    draw_text(
        ctx,
        rt,
        lang,
        &shown,
        DWRITE_FONT_WEIGHT_NORMAL,
        13.0,
        mid_r,
        &text_pri,
        DWRITE_TEXT_ALIGNMENT_CENTER,
        DWRITE_PARAGRAPH_ALIGNMENT_CENTER,
    )?;

    draw_text(
        ctx,
        rt,
        lang,
        "+",
        DWRITE_FONT_WEIGHT_NORMAL,
        13.0,
        inc_r,
        &text_pri,
        DWRITE_TEXT_ALIGNMENT_CENTER,
        DWRITE_PARAGRAPH_ALIGNMENT_CENTER,
    )
}

#[allow(clippy::too_many_arguments)]
unsafe fn draw_button(
    ctx: &RenderContext,
    rt: &ID2D1HwndRenderTarget,
    lang: Language,
    pal: &Palette,
    r: D2D_RECT_F,
    label: &str,
    hovered: bool,
) -> windows::core::Result<()> {
    let bg = if hovered { pal.btn_hover } else { pal.btn_bg };
    let bg_brush = rt.CreateSolidColorBrush(&bg, None)?;
    rt.FillRoundedRectangle(
        &D2D1_ROUNDED_RECT {
            rect: r,
            radiusX: 6.0,
            radiusY: 6.0,
        },
        &bg_brush,
    );
    let fg_brush = rt.CreateSolidColorBrush(&pal.text_primary, None)?;
    draw_text(
        ctx,
        rt,
        lang,
        label,
        DWRITE_FONT_WEIGHT_NORMAL,
        13.5,
        r,
        &fg_brush,
        DWRITE_TEXT_ALIGNMENT_CENTER,
        DWRITE_PARAGRAPH_ALIGNMENT_CENTER,
    )
}

unsafe fn draw_focus_ring(
    rt: &ID2D1HwndRenderTarget,
    pal: &Palette,
    r: D2D_RECT_F,
) -> windows::core::Result<()> {
    let ring = D2D1_ROUNDED_RECT {
        rect: D2D_RECT_F {
            left: r.left - 1.5,
            top: r.top - 1.5,
            right: r.right + 1.5,
            bottom: r.bottom + 1.5,
        },
        radiusX: 6.0,
        radiusY: 6.0,
    };
    let brush = rt.CreateSolidColorBrush(&pal.accent, None)?;
    rt.DrawRoundedRectangle(&ring, &brush, 1.8, None);
    Ok(())
}

#[allow(clippy::too_many_arguments)]
unsafe fn draw_text(
    ctx: &RenderContext,
    rt: &ID2D1HwndRenderTarget,
    language: Language,
    text: &str,
    weight: DWRITE_FONT_WEIGHT,
    size: f32,
    layout: D2D_RECT_F,
    brush: &windows::Win32::Graphics::Direct2D::ID2D1SolidColorBrush,
    align: DWRITE_TEXT_ALIGNMENT,
    valign: DWRITE_PARAGRAPH_ALIGNMENT,
) -> windows::core::Result<()> {
    draw_ui_text(
        ctx,
        rt,
        language,
        text,
        weight,
        size,
        layout,
        brush,
        align,
        valign,
        false,
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cleaning_areas_place_aggressive_regions_at_bottom() {
        let areas: Vec<SettingsHit> = compute_settings_hit_regions(SettingsTab::Cleaning, None)
            .into_iter()
            .map(|hr| hr.target)
            .filter(|t| {
                matches!(
                    t,
                    SettingsHit::ToggleAreaWorkingSets
                        | SettingsHit::ToggleAreaSystemCache
                        | SettingsHit::ToggleAreaStandbyLow
                        | SettingsHit::ToggleAreaModifiedFile
                        | SettingsHit::ToggleAreaRegistryCache
                        | SettingsHit::ToggleAreaCombineLists
                        | SettingsHit::ToggleAreaStandby
                        | SettingsHit::ToggleAreaModifiedPage
                )
            })
            .collect();
        assert_eq!(areas.len(), 8);
        assert_eq!(areas[6], SettingsHit::ToggleAreaStandby);
        assert_eq!(areas[7], SettingsHit::ToggleAreaModifiedPage);
    }

    #[test]
    fn toggles_and_checkboxes_restrict_hit_area_to_control_plus_margin() {
        // General autostart row (420 DIP width): y=116..156, card x=14..406, switch at x=356..392.
        assert_eq!(settings_hit_test(SettingsTab::General, None, 100.0, 136.0), None);
        assert_eq!(
            settings_hit_test(SettingsTab::General, None, 374.0, 136.0),
            Some(SettingsHit::ToggleAutostart)
        );
        assert_eq!(
            settings_hit_test(SettingsTab::General, None, 352.0, 136.0),
            Some(SettingsHit::ToggleAutostart)
        );
        assert_eq!(settings_hit_test(SettingsTab::General, None, 338.0, 136.0), None);

        // Cleaning working sets row: y=116..144, checkbox at x=28..43.
        assert_eq!(settings_hit_test(SettingsTab::Cleaning, None, 120.0, 130.0), None);
        assert_eq!(
            settings_hit_test(SettingsTab::Cleaning, None, 35.0, 130.0),
            Some(SettingsHit::ToggleAreaWorkingSets)
        );
        assert_eq!(
            settings_hit_test(SettingsTab::Cleaning, None, 24.0, 130.0),
            Some(SettingsHit::ToggleAreaWorkingSets)
        );
        assert_eq!(settings_hit_test(SettingsTab::Cleaning, None, 58.0, 130.0), None);
    }

    #[test]
    fn keyboard_focus_order_and_ring_rects_cover_all_tabs_and_dropdowns() {
        for tab in [SettingsTab::General, SettingsTab::Cleaning, SettingsTab::Tray] {
            let targets = focusable_targets(tab, None);
            assert_eq!(targets[0], SettingsHit::BackToOverview);
            assert_eq!(*targets.last().unwrap(), SettingsHit::ResetAll);
            assert!(targets.len() >= 10);
            for t in targets {
                assert!(
                    focus_ring_rect(tab, None, t).is_some(),
                    "missing focus ring rect for {t:?} on {tab:?}"
                );
            }
        }
        for (tab, dd, expected_len) in [
            (SettingsTab::General, OpenDropdown::Language, ALL_LANGUAGES.len()),
            (SettingsTab::Tray, OpenDropdown::LeftClick, 3),
            (SettingsTab::Tray, OpenDropdown::MiddleClick, 3),
        ] {
            let targets = focusable_targets(tab, Some(dd));
            assert_eq!(targets.len(), expected_len);
            for t in targets {
                assert!(
                    focus_ring_rect(tab, Some(dd), t).is_some(),
                    "missing focus ring rect for {t:?} in {dd:?}"
                );
            }
        }
    }
}
