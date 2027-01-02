use crate::config::{AppConfig, Language};
use crate::i18n::strings_for;
use crate::memory::cleaner::CleanResult;
use crate::memory::{format_bytes, format_gb_short, MemoryStats};
use crate::render::{
    accent_color_for_percent, draw_fluent_icon, draw_ui_text, rgba, RenderContext,
};
use windows::Win32::Graphics::Direct2D::Common::{D2D1_COLOR_F, D2D_POINT_2F, D2D_RECT_F};
use windows::Win32::Graphics::Direct2D::{
    ID2D1HwndRenderTarget, D2D1_ANTIALIAS_MODE_PER_PRIMITIVE, D2D1_ROUNDED_RECT,
    D2D1_TEXT_ANTIALIAS_MODE_GRAYSCALE,
};
use windows::Win32::Graphics::DirectWrite::{
    DWRITE_FONT_WEIGHT, DWRITE_FONT_WEIGHT_MEDIUM, DWRITE_FONT_WEIGHT_NORMAL,
    DWRITE_FONT_WEIGHT_SEMI_BOLD, DWRITE_PARAGRAPH_ALIGNMENT, DWRITE_PARAGRAPH_ALIGNMENT_CENTER,
    DWRITE_TEXT_ALIGNMENT, DWRITE_TEXT_ALIGNMENT_CENTER, DWRITE_TEXT_ALIGNMENT_LEADING,
    DWRITE_TEXT_ALIGNMENT_TRAILING,
};

pub const FLYOUT_WIDTH_DIP: f32 = 420.0;
pub const FLYOUT_HEIGHT_DIP: f32 = 336.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FlyoutPaintTarget {
    OpenSettings,
    CleanButton,
}

#[derive(Debug, Clone, Copy)]
pub struct HitRegion {
    pub target: FlyoutPaintTarget,
    pub rect: D2D_RECT_F,
}

pub struct PaintState<'a> {
    pub stats: &'a MemoryStats,
    pub config: &'a AppConfig,
    pub dark_mode: bool,
    pub has_backdrop: bool,
    pub is_elevated: bool,
    pub is_cleaning: bool,
    pub last_clean: Option<&'a CleanResult>,
    pub hover: Option<FlyoutPaintTarget>,
    pub pressed: Option<FlyoutPaintTarget>,
}

fn rect(left: f32, top: f32, width: f32, height: f32) -> D2D_RECT_F {
    D2D_RECT_F {
        left,
        top,
        right: left + width,
        bottom: top + height,
    }
}

pub fn point_in_rect(x: f32, y: f32, r: &D2D_RECT_F) -> bool {
    x >= r.left && x <= r.right && y >= r.top && y <= r.bottom
}

pub fn compute_hit_regions() -> [HitRegion; 2] {
    [
        HitRegion {
            target: FlyoutPaintTarget::OpenSettings,
            rect: rect(372.0, 14.0, 32.0, 32.0),
        },
        HitRegion {
            target: FlyoutPaintTarget::CleanButton,
            rect: rect(16.0, 254.0, 388.0, 42.0),
        },
    ]
}

pub fn hit_test(x_dip: f32, y_dip: f32) -> Option<FlyoutPaintTarget> {
    compute_hit_regions()
        .into_iter()
        .find(|hr| point_in_rect(x_dip, y_dip, &hr.rect))
        .map(|hr| hr.target)
}

struct Palette {
    clear_bg: D2D1_COLOR_F,
    card_bg: D2D1_COLOR_F,
    card_border: D2D1_COLOR_F,
    track_bg: D2D1_COLOR_F,
    text_primary: D2D1_COLOR_F,
    text_secondary: D2D1_COLOR_F,
    pill_bg: D2D1_COLOR_F,
    pill_hover: D2D1_COLOR_F,
    accent: D2D1_COLOR_F,
    accent_hover: D2D1_COLOR_F,
    accent_pressed: D2D1_COLOR_F,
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
                track_bg: rgba(255, 255, 255, 0.14),
                text_primary: rgba(255, 255, 255, 1.0),
                text_secondary: rgba(232, 236, 244, 0.80),
                pill_bg: rgba(255, 255, 255, 0.08),
                pill_hover: rgba(255, 255, 255, 0.16),
                accent: rgba(0, 120, 212, 0.95),
                accent_hover: rgba(24, 140, 228, 0.98),
                accent_pressed: rgba(0, 102, 184, 0.98),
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
                track_bg: rgba(0, 0, 0, 0.10),
                text_primary: rgba(22, 24, 28, 0.96),
                text_secondary: rgba(72, 78, 88, 0.80),
                pill_bg: rgba(0, 0, 0, 0.06),
                pill_hover: rgba(0, 0, 0, 0.12),
                accent: rgba(0, 103, 192, 0.96),
                accent_hover: rgba(16, 118, 206, 0.98),
                accent_pressed: rgba(0, 88, 168, 0.98),
                divider: rgba(0, 0, 0, 0.06),
            }
        }
    }
}

pub fn paint_flyout(
    ctx: &RenderContext,
    rt: &ID2D1HwndRenderTarget,
    state: &PaintState<'_>,
) -> windows::core::Result<()> {
    let lang = state.config.language;
    let s = strings_for(lang);
    let pal = Palette::for_theme(state.dark_mode, state.has_backdrop);
    let accent_metric = accent_color_for_percent(
        state.stats.load_percent,
        state.config.warning_percent,
        state.config.danger_percent,
        state.dark_mode,
    );

    unsafe {
        rt.SetAntialiasMode(D2D1_ANTIALIAS_MODE_PER_PRIMITIVE);
        rt.SetTextAntialiasMode(D2D1_TEXT_ANTIALIAS_MODE_GRAYSCALE);
        rt.SetTextRenderingParams(&ctx.text_rendering_params);

        rt.BeginDraw();
        rt.Clear(Some(&pal.clear_bg));

        let text_pri = rt.CreateSolidColorBrush(&pal.text_primary, None)?;
        let text_sec = rt.CreateSolidColorBrush(&pal.text_secondary, None)?;

        // Header: App title + status badge + Settings button
        draw_text(
            ctx,
            rt,
            lang,
            s.app_name,
            DWRITE_FONT_WEIGHT_SEMI_BOLD,
            19.0,
            rect(18.0, 14.0, 102.0, 30.0),
            &text_pri,
            DWRITE_TEXT_ALIGNMENT_LEADING,
            DWRITE_PARAGRAPH_ALIGNMENT_CENTER,
        )?;

        let badge_text = if state.is_elevated {
            s.badge_admin
        } else {
            s.badge_standard
        };
        let badge_bg = if state.is_elevated {
            rgba(34, 197, 94, if state.dark_mode { 0.22 } else { 0.16 })
        } else {
            rgba(245, 158, 11, if state.dark_mode { 0.22 } else { 0.16 })
        };
        let badge_fg = if state.is_elevated {
            if state.dark_mode {
                rgba(134, 239, 172, 1.0)
            } else {
                rgba(21, 128, 61, 1.0)
            }
        } else if state.dark_mode {
            rgba(253, 224, 71, 1.0)
        } else {
            rgba(161, 98, 7, 1.0)
        };
        let badge_rect = rect(126.0, 20.0, 64.0, 20.0);
        let badge_bg_brush = rt.CreateSolidColorBrush(&badge_bg, None)?;
        rt.FillRoundedRectangle(
            &D2D1_ROUNDED_RECT {
                rect: badge_rect,
                radiusX: 10.0,
                radiusY: 10.0,
            },
            &badge_bg_brush,
        );
        let badge_fg_brush = rt.CreateSolidColorBrush(&badge_fg, None)?;
        draw_text(
            ctx,
            rt,
            lang,
            badge_text,
            DWRITE_FONT_WEIGHT_NORMAL,
            12.0,
            badge_rect,
            &badge_fg_brush,
            DWRITE_TEXT_ALIGNMENT_CENTER,
            DWRITE_PARAGRAPH_ALIGNMENT_CENTER,
        )?;

        // Settings button (Fluent gear icon)
        let settings_rect = rect(372.0, 14.0, 32.0, 32.0);
        let s_bg = if state.pressed == Some(FlyoutPaintTarget::OpenSettings)
            || state.hover == Some(FlyoutPaintTarget::OpenSettings)
        {
            pal.pill_hover
        } else {
            pal.pill_bg
        };
        let s_brush = rt.CreateSolidColorBrush(&s_bg, None)?;
        rt.FillRoundedRectangle(
            &D2D1_ROUNDED_RECT {
                rect: settings_rect,
                radiusX: 8.0,
                radiusY: 8.0,
            },
            &s_brush,
        );
        draw_fluent_icon(ctx, rt, "\u{E713}", 16.5, settings_rect, &text_pri)?;

        // Card 1: Physical RAM
        let frac = (state.stats.load_percent.min(100) as f32) / 100.0;
        draw_bar_card(
            ctx,
            rt,
            lang,
            &pal,
            rect(16.0, 58.0, 388.0, 56.0),
            s.label_physical,
            &format!(
                "{} / {}  ({:.1}%)",
                format_gb_short(state.stats.used_phys),
                format_gb_short(state.stats.total_phys),
                state.stats.load_percent_f
            ),
            frac,
            accent_metric,
        )?;

        // Card 2: Virtual / Committed Memory
        let commit_frac = (state.stats.commit_percent_f as f32 / 100.0).clamp(0.0, 1.0);
        let commit_color = if state.dark_mode {
            rgba(167, 139, 250, 1.0)
        } else {
            rgba(109, 40, 217, 1.0)
        };
        draw_bar_card(
            ctx,
            rt,
            lang,
            &pal,
            rect(16.0, 122.0, 388.0, 56.0),
            s.label_virtual,
            &format!(
                "{} / {}  ({:.1}%)",
                format_gb_short(state.stats.commit_total_bytes),
                format_gb_short(state.stats.commit_limit_bytes),
                state.stats.commit_percent_f
            ),
            commit_frac,
            commit_color,
        )?;

        // Card 3: System Working Set & Processes
        let card3 = rect(16.0, 186.0, 388.0, 54.0);
        draw_card_bg(rt, &pal, card3, 10.0)?;
        let div_brush = rt.CreateSolidColorBrush(&pal.divider, None)?;
        rt.DrawLine(
            D2D_POINT_2F { x: 210.0, y: 196.0 },
            D2D_POINT_2F { x: 210.0, y: 230.0 },
            &div_brush,
            1.0,
            None,
        );

        draw_text(
            ctx,
            rt,
            lang,
            s.label_system_ws,
            DWRITE_FONT_WEIGHT_NORMAL,
            13.0,
            rect(30.0, 193.0, 166.0, 18.0),
            &text_sec,
            DWRITE_TEXT_ALIGNMENT_LEADING,
            DWRITE_PARAGRAPH_ALIGNMENT_CENTER,
        )?;
        draw_text(
            ctx,
            rt,
            lang,
            &format_bytes(state.stats.system_ws_bytes),
            DWRITE_FONT_WEIGHT_SEMI_BOLD,
            14.5,
            rect(30.0, 212.0, 166.0, 22.0),
            &text_pri,
            DWRITE_TEXT_ALIGNMENT_LEADING,
            DWRITE_PARAGRAPH_ALIGNMENT_CENTER,
        )?;

        draw_text(
            ctx,
            rt,
            lang,
            s.label_processes,
            DWRITE_FONT_WEIGHT_NORMAL,
            13.0,
            rect(224.0, 193.0, 166.0, 18.0),
            &text_sec,
            DWRITE_TEXT_ALIGNMENT_LEADING,
            DWRITE_PARAGRAPH_ALIGNMENT_CENTER,
        )?;
        draw_text(
            ctx,
            rt,
            lang,
            &format!("{}", state.stats.process_count),
            DWRITE_FONT_WEIGHT_SEMI_BOLD,
            14.5,
            rect(224.0, 212.0, 166.0, 22.0),
            &text_pri,
            DWRITE_TEXT_ALIGNMENT_LEADING,
            DWRITE_PARAGRAPH_ALIGNMENT_CENTER,
        )?;

        // Primary Clean button
        let btn_rect = rect(16.0, 254.0, 388.0, 42.0);
        let btn_color = if state.is_cleaning {
            if state.dark_mode {
                rgba(0, 120, 212, 0.56)
            } else {
                rgba(0, 103, 192, 0.58)
            }
        } else if state.pressed == Some(FlyoutPaintTarget::CleanButton) {
            pal.accent_pressed
        } else if state.hover == Some(FlyoutPaintTarget::CleanButton) {
            pal.accent_hover
        } else {
            pal.accent
        };
        let btn_brush = rt.CreateSolidColorBrush(&btn_color, None)?;
        rt.FillRoundedRectangle(
            &D2D1_ROUNDED_RECT {
                rect: btn_rect,
                radiusX: 10.0,
                radiusY: 10.0,
            },
            &btn_brush,
        );
        let label_color = if state.is_cleaning {
            rgba(255, 255, 255, 0.88)
        } else {
            rgba(255, 255, 255, 1.0)
        };
        let white_brush = rt.CreateSolidColorBrush(&label_color, None)?;
        let btn_label = if state.is_cleaning {
            s.btn_cleaning
        } else if state.is_elevated {
            s.btn_clean
        } else {
            s.btn_elevate_clean
        };
        draw_text(
            ctx,
            rt,
            lang,
            btn_label,
            DWRITE_FONT_WEIGHT_MEDIUM,
            14.5,
            btn_rect,
            &white_brush,
            DWRITE_TEXT_ALIGNMENT_CENTER,
            DWRITE_PARAGRAPH_ALIGNMENT_CENTER,
        )?;

        // Optional clean result line directly under the button.
        if !state.is_cleaning {
            if let Some(res) = state.last_clean {
                let status_text = if res.requires_admin {
                    s.status_need_admin.to_string()
                } else if res.operations_attempted == 0 {
                    s.status_no_area.to_string()
                } else if res.freed_bytes > 0 {
                    format!("{} {}", s.status_freed_prefix, format_bytes(res.freed_bytes))
                } else {
                    s.status_no_gain.to_string()
                };
                let status_brush = if res.freed_bytes > 0 {
                    rt.CreateSolidColorBrush(
                        &if state.dark_mode {
                            rgba(134, 239, 172, 0.95)
                        } else {
                            rgba(21, 128, 61, 0.95)
                        },
                        None,
                    )?
                } else {
                    text_sec
                };
                draw_text(
                    ctx,
                    rt,
                    lang,
                    &status_text,
                    DWRITE_FONT_WEIGHT_NORMAL,
                    13.0,
                    rect(16.0, 302.0, 388.0, 24.0),
                    &status_brush,
                    DWRITE_TEXT_ALIGNMENT_CENTER,
                    DWRITE_PARAGRAPH_ALIGNMENT_CENTER,
                )?;
            }
        }

        rt.EndDraw(None, None)
    }
}

unsafe fn draw_card_bg(
    rt: &ID2D1HwndRenderTarget,
    pal: &Palette,
    r: D2D_RECT_F,
    radius: f32,
) -> windows::core::Result<()> {
    let rr = D2D1_ROUNDED_RECT {
        rect: r,
        radiusX: radius,
        radiusY: radius,
    };
    let bg = rt.CreateSolidColorBrush(&pal.card_bg, None)?;
    rt.FillRoundedRectangle(&rr, &bg);
    let border = rt.CreateSolidColorBrush(&pal.card_border, None)?;
    rt.DrawRoundedRectangle(&rr, &border, 1.0, None);
    Ok(())
}

#[allow(clippy::too_many_arguments)]
unsafe fn draw_bar_card(
    ctx: &RenderContext,
    rt: &ID2D1HwndRenderTarget,
    language: Language,
    pal: &Palette,
    r: D2D_RECT_F,
    title: &str,
    value: &str,
    frac: f32,
    fill_color: D2D1_COLOR_F,
) -> windows::core::Result<()> {
    draw_card_bg(rt, pal, r, 10.0)?;
    let text_pri = rt.CreateSolidColorBrush(&pal.text_primary, None)?;
    let text_sec = rt.CreateSolidColorBrush(&pal.text_secondary, None)?;

    draw_text(
        ctx,
        rt,
        language,
        title,
        DWRITE_FONT_WEIGHT_MEDIUM,
        14.0,
        rect(r.left + 14.0, r.top + 9.0, 122.0, 21.0),
        &text_pri,
        DWRITE_TEXT_ALIGNMENT_LEADING,
        DWRITE_PARAGRAPH_ALIGNMENT_CENTER,
    )?;
    draw_text(
        ctx,
        rt,
        language,
        value,
        DWRITE_FONT_WEIGHT_NORMAL,
        13.5,
        rect(r.left + 138.0, r.top + 9.0, r.right - r.left - 152.0, 21.0),
        &text_sec,
        DWRITE_TEXT_ALIGNMENT_TRAILING,
        DWRITE_PARAGRAPH_ALIGNMENT_CENTER,
    )?;

    let bar_x = r.left + 14.0;
    let bar_y = r.top + 38.0;
    let bar_w = r.right - r.left - 28.0;
    let bar_h = 6.0;
    let track = rt.CreateSolidColorBrush(&pal.track_bg, None)?;
    rt.FillRoundedRectangle(
        &D2D1_ROUNDED_RECT {
            rect: rect(bar_x, bar_y, bar_w, bar_h),
            radiusX: 3.0,
            radiusY: 3.0,
        },
        &track,
    );
    let fill_w = (bar_w * frac.clamp(0.0, 1.0)).max(if frac > 0.0 { 4.0 } else { 0.0 });
    if fill_w > 0.0 {
        let fill = rt.CreateSolidColorBrush(&fill_color, None)?;
        rt.FillRoundedRectangle(
            &D2D1_ROUNDED_RECT {
                rect: rect(bar_x, bar_y, fill_w, bar_h),
                radiusX: 3.0,
                radiusY: 3.0,
            },
            &fill,
        );
    }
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
