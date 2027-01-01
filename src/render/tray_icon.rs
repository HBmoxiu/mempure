use crate::config::{AppConfig, COLOR_TEXT_AUTO};
use crate::render::{rgb_hex, rgba, RenderContext};
use std::ptr::null_mut;
use windows::core::{w, PCWSTR};
use windows::Win32::Graphics::Direct2D::Common::{
    D2D1_ALPHA_MODE_PREMULTIPLIED, D2D1_PIXEL_FORMAT, D2D_POINT_2F, D2D_RECT_F,
};
use windows::Win32::Graphics::Direct2D::{
    ID2D1RenderTarget, D2D1_ANTIALIAS_MODE_PER_PRIMITIVE, D2D1_DRAW_TEXT_OPTIONS_NO_SNAP,
    D2D1_RENDER_TARGET_PROPERTIES, D2D1_RENDER_TARGET_TYPE_DEFAULT, D2D1_ROUNDED_RECT,
    D2D1_TEXT_ANTIALIAS_MODE_GRAYSCALE,
};
use windows::Win32::Graphics::DirectWrite::{
    DWRITE_FONT_STRETCH_NORMAL, DWRITE_FONT_STYLE_NORMAL, DWRITE_FONT_WEIGHT,
    DWRITE_PARAGRAPH_ALIGNMENT_CENTER, DWRITE_TEXT_ALIGNMENT_CENTER, DWRITE_WORD_WRAPPING_NO_WRAP,
};
use windows::Win32::Graphics::Dxgi::Common::DXGI_FORMAT_B8G8R8A8_UNORM;
use windows::Win32::Graphics::Gdi::{
    CreateBitmap, CreateDIBSection, DeleteObject, BITMAPINFO, BITMAPINFOHEADER, BI_RGB,
    DIB_RGB_COLORS, HBITMAP, HDC,
};
use windows::Win32::Graphics::Imaging::{
    GUID_WICPixelFormat32bppPBGRA, IWICBitmap, WICBitmapCacheOnLoad,
};
use windows::Win32::UI::HiDpi::GetSystemMetricsForDpi;
use windows::Win32::UI::WindowsAndMessaging::{
    CreateIconIndirect, DestroyIcon, HICON, ICONINFO, SM_CXSMICON,
};

pub struct OwnedIcon(pub HICON);

impl OwnedIcon {
    #[cfg(test)]
    pub fn is_valid(&self) -> bool {
        !self.0.0.is_null()
    }
}

impl Drop for OwnedIcon {
    fn drop(&mut self) {
        if !self.0.0.is_null() {
            unsafe {
                let _ = DestroyIcon(self.0);
            }
            self.0 = HICON::default();
        }
    }
}

pub fn tray_icon_size_for_dpi(dpi: u32) -> u32 {
    let raw = unsafe { GetSystemMetricsForDpi(SM_CXSMICON, dpi.max(96)) };
    raw.clamp(16, 64) as u32
}

pub fn render_tray_icon(
    ctx: &RenderContext,
    percent: u8,
    dpi: u32,
    config: &AppConfig,
    dark_taskbar: bool,
) -> Result<OwnedIcon, String> {
    let (size, pixels) = render_tray_pixels(ctx, percent, dpi, config, dark_taskbar)?;
    create_icon_from_pbgra(size, &pixels)
}

fn render_tray_pixels(
    ctx: &RenderContext,
    percent: u8,
    dpi: u32,
    config: &AppConfig,
    dark_taskbar: bool,
) -> Result<(u32, Vec<u8>), String> {
    let size = tray_icon_size_for_dpi(dpi);
    let fsize = size as f32;
    let clamped_pct = percent.min(99);
    let text = if percent >= 100 {
        "99".to_string()
    } else {
        format!("{clamped_pct}")
    };
    let text_w: Vec<u16> = text.encode_utf16().collect();
    let font_w: Vec<u16> = config
        .tray_font
        .encode_utf16()
        .chain(std::iter::once(0))
        .collect();

    let wic_bitmap: IWICBitmap = unsafe {
        ctx.wic_factory
            .CreateBitmap(size, size, &GUID_WICPixelFormat32bppPBGRA, WICBitmapCacheOnLoad)
            .map_err(|e| format!("WIC CreateBitmap failed: {e}"))?
    };

    let rt_props = D2D1_RENDER_TARGET_PROPERTIES {
        r#type: D2D1_RENDER_TARGET_TYPE_DEFAULT,
        pixelFormat: D2D1_PIXEL_FORMAT {
            format: DXGI_FORMAT_B8G8R8A8_UNORM,
            alphaMode: D2D1_ALPHA_MODE_PREMULTIPLIED,
        },
        dpiX: 96.0,
        dpiY: 96.0,
        ..Default::default()
    };

    let rt: ID2D1RenderTarget = unsafe {
        ctx.d2d_factory
            .CreateWicBitmapRenderTarget(&wic_bitmap, &rt_props)
            .map_err(|e| format!("CreateWicBitmapRenderTarget failed: {e}"))?
    };

    let alert_rgb = if percent >= config.danger_percent {
        Some(config.color_danger)
    } else if percent >= config.warning_percent {
        Some(config.color_warning)
    } else {
        None
    };

    let dpi_scale = dpi.max(96) as f32 / 96.0;
    let scaled_font = config.tray_font_size as f32 * dpi_scale * 1.15;
    let font_weight = DWRITE_FONT_WEIGHT(config.tray_font_weight.clamp(100, 900) as i32);

    let (text_color, font_size, draw_shadow) = if alert_rgb.is_some() {
        let fg = if config.color_text == COLOR_TEXT_AUTO {
            rgba(255, 255, 255, 1.0)
        } else {
            rgb_hex(config.color_text, 1.0)
        };
        (
            fg,
            (scaled_font * 0.88).clamp(fsize * 0.42, fsize * 0.74),
            true,
        )
    } else {
        let fg = if config.color_text == COLOR_TEXT_AUTO {
            if dark_taskbar {
                rgba(255, 255, 255, 1.0)
            } else {
                rgba(24, 24, 28, 1.0)
            }
        } else {
            rgb_hex(config.color_text, 1.0)
        };
        let size_clamped = if text.len() == 1 {
            scaled_font.clamp(fsize * 0.48, fsize * 0.90)
        } else {
            scaled_font.clamp(fsize * 0.45, fsize * 0.84)
        };
        (fg, size_clamped, false)
    };

    let stride = size * 4;
    let mut pixels = vec![0u8; (stride * size) as usize];
    let rc = windows::Win32::Graphics::Imaging::WICRect {
        X: 0,
        Y: 0,
        Width: size as i32,
        Height: size as i32,
    };

    unsafe {
        // Always render with crisp anti-aliasing (grayscale preserves transparent alpha edges).
        rt.SetAntialiasMode(D2D1_ANTIALIAS_MODE_PER_PRIMITIVE);
        rt.SetTextAntialiasMode(D2D1_TEXT_ANTIALIAS_MODE_GRAYSCALE);

        // Build DirectWrite layout once and center using overhang metrics as the initial guess.
        let (layout, dx, dy) = build_centered_layout(
            ctx,
            &text_w,
            PCWSTR(font_w.as_ptr()),
            font_weight,
            font_size,
            fsize,
        )?;

        // Pass 1: rasterize glyph ink alone without baseline snapping to measure exact pixel bounds.
        rt.BeginDraw();
        rt.Clear(Some(&rgba(0, 0, 0, 0.0)));
        let measure_brush = rt
            .CreateSolidColorBrush(&rgba(255, 255, 255, 1.0), None)
            .map_err(|e| format!("CreateSolidColorBrush failed: {e}"))?;
        rt.DrawTextLayout(
            D2D_POINT_2F { x: dx, y: dy },
            &layout,
            &measure_brush,
            D2D1_DRAW_TEXT_OPTIONS_NO_SNAP,
        );
        rt.EndDraw(None, None)
            .map_err(|e| format!("Tray measure EndDraw failed: {e}"))?;

        wic_bitmap
            .CopyPixels(&rc, stride, &mut pixels)
            .map_err(|e| format!("WIC CopyPixels (measure) failed: {e}"))?;

        let (final_x, final_y) = if let Some((min_x, max_x, min_y, max_y)) =
            measure_ink_bounds(size, &pixels)
        {
            let ink_cx = (min_x as f32 + max_x as f32 + 1.0) * 0.5;
            let ink_cy = (min_y as f32 + max_y as f32 + 1.0) * 0.5;
            let corr_x = (fsize * 0.5 - ink_cx).clamp(-fsize * 0.25, fsize * 0.25);
            let corr_y = (fsize * 0.5 - ink_cy).clamp(-fsize * 0.25, fsize * 0.25);
            (dx + corr_x, dy + corr_y)
        } else {
            (dx, dy)
        };

        // Pass 2: composite full-canvas alert pill (if any), micro-shadow, and optically centered digits.
        rt.BeginDraw();
        rt.Clear(Some(&rgba(0, 0, 0, 0.0)));

        if let Some(bg_rgb) = alert_rgb {
            let pad = 0.0;
            let radius = (fsize * 0.19).max(3.2);
            let box_rr = D2D1_ROUNDED_RECT {
                rect: D2D_RECT_F {
                    left: pad,
                    top: pad,
                    right: fsize - pad,
                    bottom: fsize - pad,
                },
                radiusX: radius,
                radiusY: radius,
            };
            let bg_brush = rt
                .CreateSolidColorBrush(&rgb_hex(bg_rgb, 0.98), None)
                .map_err(|e| format!("CreateSolidColorBrush failed: {e}"))?;
            rt.FillRoundedRectangle(&box_rr, &bg_brush);
        }

        if draw_shadow {
            let shadow_brush = rt
                .CreateSolidColorBrush(&rgba(0, 0, 0, 0.22), None)
                .map_err(|e| format!("CreateSolidColorBrush failed: {e}"))?;
            rt.DrawTextLayout(
                D2D_POINT_2F {
                    x: final_x,
                    y: final_y + (fsize * 0.025).max(0.4),
                },
                &layout,
                &shadow_brush,
                D2D1_DRAW_TEXT_OPTIONS_NO_SNAP,
            );
        }

        let text_brush = rt
            .CreateSolidColorBrush(&text_color, None)
            .map_err(|e| format!("CreateSolidColorBrush failed: {e}"))?;
        rt.DrawTextLayout(
            D2D_POINT_2F {
                x: final_x,
                y: final_y,
            },
            &layout,
            &text_brush,
            D2D1_DRAW_TEXT_OPTIONS_NO_SNAP,
        );

        rt.EndDraw(None, None)
            .map_err(|e| format!("Tray EndDraw failed: {e}"))?;

        wic_bitmap
            .CopyPixels(&rc, stride, &mut pixels)
            .map_err(|e| format!("WIC CopyPixels failed: {e}"))?;
    }

    Ok((size, pixels))
}

fn measure_ink_bounds(size: u32, pixels: &[u8]) -> Option<(u32, u32, u32, u32)> {
    let scan = |min_alpha: u8| -> Option<(u32, u32, u32, u32)> {
        let mut min_x = size;
        let mut max_x = 0u32;
        let mut min_y = size;
        let mut max_y = 0u32;
        let mut found = false;
        for y in 0..size {
            for x in 0..size {
                let alpha = pixels[((y * size + x) * 4 + 3) as usize];
                if alpha >= min_alpha {
                    found = true;
                    min_x = min_x.min(x);
                    max_x = max_x.max(x);
                    min_y = min_y.min(y);
                    max_y = max_y.max(y);
                }
            }
        }
        found.then_some((min_x, max_x, min_y, max_y))
    };

    scan(48).or_else(|| scan(1))
}

unsafe fn build_centered_layout(
    ctx: &RenderContext,
    text: &[u16],
    font_family: PCWSTR,
    weight: DWRITE_FONT_WEIGHT,
    font_size: f32,
    canvas: f32,
) -> Result<(windows::Win32::Graphics::DirectWrite::IDWriteTextLayout, f32, f32), String> {
    let format = ctx
        .dwrite_factory
        .CreateTextFormat(
            font_family,
            None,
            weight,
            DWRITE_FONT_STYLE_NORMAL,
            DWRITE_FONT_STRETCH_NORMAL,
            font_size,
            w!(""),
        )
        .map_err(|e| format!("CreateTextFormat failed: {e}"))?;
    format
        .SetTextAlignment(DWRITE_TEXT_ALIGNMENT_CENTER)
        .map_err(|e| format!("SetTextAlignment failed: {e}"))?;
    format
        .SetParagraphAlignment(DWRITE_PARAGRAPH_ALIGNMENT_CENTER)
        .map_err(|e| format!("SetParagraphAlignment failed: {e}"))?;
    format
        .SetWordWrapping(DWRITE_WORD_WRAPPING_NO_WRAP)
        .map_err(|e| format!("SetWordWrapping failed: {e}"))?;

    let layout = ctx
        .dwrite_factory
        .CreateTextLayout(text, &format, canvas, canvas)
        .map_err(|e| format!("CreateTextLayout failed: {e}"))?;
    let overhang = layout
        .GetOverhangMetrics()
        .map_err(|e| format!("GetOverhangMetrics failed: {e}"))?;

    let dx = (overhang.left - overhang.right) * 0.5;
    let dy = (overhang.top - overhang.bottom) * 0.5;
    Ok((layout, dx, dy))
}

fn create_icon_from_pbgra(size: u32, pixels: &[u8]) -> Result<OwnedIcon, String> {
    unsafe {
        let bmi = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER {
                biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: size as i32,
                biHeight: -(size as i32),
                biPlanes: 1,
                biBitCount: 32,
                biCompression: BI_RGB.0,
                ..Default::default()
            },
            ..Default::default()
        };

        let mut bits: *mut std::ffi::c_void = null_mut();
        let color_bmp: HBITMAP = CreateDIBSection(
            HDC::default(),
            &bmi,
            DIB_RGB_COLORS,
            &mut bits,
            None,
            0,
        )
        .map_err(|e| format!("CreateDIBSection failed: {e}"))?;

        if bits.is_null() {
            let _ = DeleteObject(color_bmp);
            return Err("CreateDIBSection returned null buffer".to_string());
        }

        std::ptr::copy_nonoverlapping(pixels.as_ptr(), bits as *mut u8, pixels.len());

        let mask_stride = ((size + 15) / 16) * 2;
        let mask_bits = vec![0u8; (mask_stride * size) as usize];
        let mask_bmp: HBITMAP =
            CreateBitmap(size as i32, size as i32, 1, 1, Some(mask_bits.as_ptr() as _));
        if mask_bmp.0.is_null() {
            let _ = DeleteObject(color_bmp);
            return Err("CreateBitmap(mask) failed".to_string());
        }

        let info = ICONINFO {
            fIcon: true.into(),
            xHotspot: 0,
            yHotspot: 0,
            hbmMask: mask_bmp,
            hbmColor: color_bmp,
        };
        let icon_res = CreateIconIndirect(&info);

        let _ = DeleteObject(color_bmp);
        let _ = DeleteObject(mask_bmp);

        let icon = icon_res.map_err(|e| format!("CreateIconIndirect failed: {e}"))?;
        if icon.0.is_null() {
            return Err("CreateIconIndirect returned null icon".to_string());
        }
        Ok(OwnedIcon(icon))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use windows::Win32::System::Com::{CoInitializeEx, COINIT_APARTMENTTHREADED};

    #[test]
    fn renders_native_icons_normal_warning_danger() {
        unsafe {
            let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
        }
        let ctx = RenderContext::new().expect("RenderContext::new");
        let dpis = [96u32, 120, 144, 192];
        let cfg = AppConfig::default();

        for dpi in dpis {
            for dark in [true, false] {
                for pct in [0u8, 5, 42, 75, 95, 100] {
                    let icon = render_tray_icon(&ctx, pct, dpi, &cfg, dark)
                        .expect("render_tray_icon should succeed");
                    assert!(icon.is_valid(), "icon invalid for dpi={dpi}, pct={pct}");
                }
            }
        }

        let mut custom = AppConfig::default();
        custom.color_text = 0x00FF_EE00;
        custom.color_warning = 0x00FA_8C16;
        custom.color_danger = 0x00DC_2626;
        custom.tray_font_size = 12;
        for pct in [28u8, 78, 92] {
            let icon =
                render_tray_icon(&ctx, pct, 144, &custom, true).expect("custom color render");
            assert!(icon.is_valid());
        }
    }

    #[test]
    fn transparent_digits_are_optically_centered() {
        unsafe {
            let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
        }
        let ctx = RenderContext::new().expect("RenderContext::new");

        for font in ["Segoe UI", "Segoe UI Semibold"] {
            let mut cfg = AppConfig::default();
            cfg.tray_font = font.to_string();
            cfg.tray_font_size = 11;
            cfg.tray_font_weight = 600;

            for dpi in [120u32, 144] {
                for pct in [24u8, 27, 68] {
                    let (size, pixels) = render_tray_pixels(&ctx, pct, dpi, &cfg, true)
                        .expect("render_tray_pixels should succeed");
                    let (min_x, max_x, min_y, max_y) =
                        measure_ink_bounds(size, &pixels).expect("no visible glyph pixels");
                    let pad_left = min_x as i32;
                    let pad_right = (size - 1 - max_x) as i32;
                    let pad_top = min_y as i32;
                    let pad_bottom = (size - 1 - max_y) as i32;
                    if dpi == 120 && pct == 27 {
                        eprintln!(
                            "transparent {font} dpi={dpi} size={size} pct={pct}: left={pad_left} right={pad_right} top={pad_top} bottom={pad_bottom} (h={})",
                            max_y - min_y + 1
                        );
                    }
                    assert!(
                        (pad_left - pad_right).abs() <= 1,
                        "horizontal imbalance for {font} dpi={dpi} pct={pct}: left={pad_left}, right={pad_right}"
                    );
                    assert!(
                        (pad_top - pad_bottom).abs() <= 1,
                        "vertical imbalance for {font} dpi={dpi} pct={pct}: top={pad_top}, bottom={pad_bottom}"
                    );
                    assert!(
                        pad_top <= pad_bottom,
                        "digit sunk downward for {font} dpi={dpi} pct={pct}: top={pad_top}, bottom={pad_bottom}"
                    );
                }
            }
        }
    }

    #[test]
    fn alert_pill_has_rounded_corners_and_centered_digits() {
        unsafe {
            let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
        }
        let ctx = RenderContext::new().expect("RenderContext::new");
        let mut cfg = AppConfig::default();
        cfg.warning_percent = 20;
        cfg.danger_percent = 50;
        cfg.tray_font_size = 11;
        cfg.tray_font_weight = 600;

        for dpi in [120u32, 144] {
            for pct in [20u8, 27, 68, 88] {
                let (size, pixels) = render_tray_pixels(&ctx, pct, dpi, &cfg, true)
                    .expect("render_tray_pixels alert should succeed");

                assert_eq!(pixels[3], 0, "top-left corner should be transparent");

                let (pill_min_x, pill_max_x, pill_min_y, pill_max_y) =
                    measure_ink_bounds(size, &pixels).expect("no visible pill pixels");
                let pill_left = pill_min_x as i32;
                let pill_right = (size - 1 - pill_max_x) as i32;
                let pill_top = pill_min_y as i32;
                let pill_bottom = (size - 1 - pill_max_y) as i32;
                assert_eq!(
                    (pill_left, pill_right, pill_top, pill_bottom),
                    (0, 0, 0, 0),
                    "pill should fill full canvas dpi={dpi} pct={pct}: ({pill_left},{pill_right},{pill_top},{pill_bottom})"
                );

                let mut min_x = size;
                let mut max_x = 0u32;
                let mut min_y = size;
                let mut max_y = 0u32;
                let mut found = false;
                for y in 0..size {
                    for x in 0..size {
                        let i = ((y * size + x) * 4) as usize;
                        let b = pixels[i];
                        let g = pixels[i + 1];
                        let r = pixels[i + 2];
                        if r.min(g).min(b) >= 180 {
                            found = true;
                            min_x = min_x.min(x);
                            max_x = max_x.max(x);
                            min_y = min_y.min(y);
                            max_y = max_y.max(y);
                        }
                    }
                }
                assert!(found, "no white digit pixels found inside alert pill");
                let pad_left = min_x as i32;
                let pad_right = (size - 1 - max_x) as i32;
                let pad_top = min_y as i32;
                let pad_bottom = (size - 1 - max_y) as i32;
                assert!(
                    (pad_left - pad_right).abs() <= 1,
                    "pill digit horizontal imbalance dpi={dpi} pct={pct}: left={pad_left}, right={pad_right}"
                );
                assert!(
                    (pad_top - pad_bottom).abs() <= 1,
                    "pill digit vertical imbalance dpi={dpi} pct={pct}: top={pad_top}, bottom={pad_bottom}"
                );
                assert!(
                    pad_top <= pad_bottom,
                    "pill digit sunk downward dpi={dpi} pct={pct}: top={pad_top}, bottom={pad_bottom}"
                );
                assert!(
                    pad_left >= 1 && pad_right >= 1 && pad_top >= 4 && pad_bottom >= 4,
                    "pill digit too close to edge dpi={dpi} pct={pct}: left={pad_left} right={pad_right} top={pad_top} bottom={pad_bottom}"
                );
            }
        }
    }
}
