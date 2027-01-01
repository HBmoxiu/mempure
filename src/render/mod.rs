pub mod flyout_paint;
pub mod settings_paint;
pub mod tray_icon;

use crate::config::Language;
use crate::i18n::resolve_language;
use std::cell::RefCell;
use std::rc::Rc;
use windows::core::{w, PCWSTR};
use windows::Win32::Foundation::BOOL;
use windows::Win32::Graphics::Direct2D::Common::{D2D1_COLOR_F, D2D_RECT_F};
use windows::Win32::Graphics::Direct2D::{
    D2D1CreateFactory, ID2D1Factory, ID2D1HwndRenderTarget, ID2D1SolidColorBrush,
    D2D1_DRAW_TEXT_OPTIONS_CLIP, D2D1_DRAW_TEXT_OPTIONS_NO_SNAP, D2D1_FACTORY_TYPE_SINGLE_THREADED,
};
use windows::Win32::Graphics::DirectWrite::{
    DWriteCreateFactory, IDWriteFactory, IDWriteFontCollection, IDWriteRenderingParams,
    IDWriteTextFormat, DWRITE_FACTORY_TYPE_SHARED, DWRITE_FONT_STRETCH_NORMAL,
    DWRITE_FONT_STYLE_NORMAL, DWRITE_FONT_WEIGHT, DWRITE_FONT_WEIGHT_NORMAL,
    DWRITE_MEASURING_MODE_NATURAL, DWRITE_PARAGRAPH_ALIGNMENT, DWRITE_PARAGRAPH_ALIGNMENT_CENTER,
    DWRITE_PIXEL_GEOMETRY_FLAT, DWRITE_RENDERING_MODE_NATURAL, DWRITE_RENDERING_MODE_OUTLINE,
    DWRITE_TEXT_ALIGNMENT, DWRITE_TEXT_ALIGNMENT_CENTER, DWRITE_WORD_WRAPPING_NO_WRAP,
    DWRITE_WORD_WRAPPING_WRAP,
};
use windows::Win32::Graphics::Imaging::{CLSID_WICImagingFactory, IWICImagingFactory};
use windows::Win32::System::Com::{CoCreateInstance, CLSCTX_INPROC_SERVER};
use windows::Win32::System::Registry::{
    RegCloseKey, RegOpenKeyExW, RegQueryValueExW, HKEY, HKEY_CURRENT_USER, KEY_READ, REG_VALUE_TYPE,
};

#[derive(Clone, Copy, PartialEq, Eq)]
struct TextFormatKey {
    is_icon: bool,
    locale_id: u8,
    weight: i32,
    size_tenths: u16,
    align: i32,
    valign: i32,
    wrap: bool,
}

#[derive(Clone)]
pub struct RenderContext {
    pub d2d_factory: ID2D1Factory,
    pub dwrite_factory: IDWriteFactory,
    pub wic_factory: IWICImagingFactory,
    pub text_rendering_params: IDWriteRenderingParams,
    pub icon_rendering_params: IDWriteRenderingParams,
    pub icon_font: PCWSTR,
    text_format_cache: Rc<RefCell<Vec<(TextFormatKey, IDWriteTextFormat)>>>,
}

fn detect_icon_font(dwrite_factory: &IDWriteFactory) -> PCWSTR {
    unsafe {
        let mut collection: Option<IDWriteFontCollection> = None;
        if dwrite_factory
            .GetSystemFontCollection(&mut collection, false)
            .is_ok()
        {
            if let Some(coll) = collection {
                let mut index = 0u32;
                let mut exists = BOOL::default();
                if coll
                    .FindFamilyName(w!("Segoe Fluent Icons"), &mut index, &mut exists)
                    .is_ok()
                    && exists.as_bool()
                {
                    return w!("Segoe Fluent Icons");
                }
            }
        }
    }
    w!("Segoe MDL2 Assets")
}

impl RenderContext {
    pub fn new() -> Result<Self, String> {
        unsafe {
            let d2d_factory: ID2D1Factory =
                D2D1CreateFactory(D2D1_FACTORY_TYPE_SINGLE_THREADED, None)
                    .map_err(|e| format!("D2D1CreateFactory failed: {e}"))?;
            let dwrite_factory: IDWriteFactory = DWriteCreateFactory(DWRITE_FACTORY_TYPE_SHARED)
                .map_err(|e| format!("DWriteCreateFactory failed: {e}"))?;
            let wic_factory: IWICImagingFactory =
                CoCreateInstance(&CLSID_WICImagingFactory, None, CLSCTX_INPROC_SERVER)
                    .map_err(|e| format!("Create WIC factory failed: {e}"))?;
            let text_rendering_params = dwrite_factory
                .CreateCustomRenderingParams(
                    1.4,
                    0.75,
                    0.0,
                    DWRITE_PIXEL_GEOMETRY_FLAT,
                    DWRITE_RENDERING_MODE_NATURAL,
                )
                .or_else(|_| dwrite_factory.CreateRenderingParams())
                .map_err(|e| format!("CreateCustomRenderingParams failed: {e}"))?;
            let icon_rendering_params = dwrite_factory
                .CreateCustomRenderingParams(
                    1.8,
                    0.0,
                    0.0,
                    DWRITE_PIXEL_GEOMETRY_FLAT,
                    DWRITE_RENDERING_MODE_OUTLINE,
                )
                .or_else(|_| dwrite_factory.CreateRenderingParams())
                .map_err(|e| format!("CreateCustomRenderingParams(icon) failed: {e}"))?;
            let icon_font = detect_icon_font(&dwrite_factory);
            Ok(Self {
                d2d_factory,
                dwrite_factory,
                wic_factory,
                text_rendering_params,
                icon_rendering_params,
                icon_font,
                text_format_cache: Rc::new(RefCell::new(Vec::with_capacity(16))),
            })
        }
    }

    #[allow(clippy::too_many_arguments)]
    pub fn get_text_format(
        &self,
        is_icon: bool,
        language: Language,
        weight: DWRITE_FONT_WEIGHT,
        size: f32,
        align: DWRITE_TEXT_ALIGNMENT,
        valign: DWRITE_PARAGRAPH_ALIGNMENT,
        wrap: bool,
    ) -> windows::core::Result<IDWriteTextFormat> {
        let (locale_id, locale) = if is_icon {
            (0u8, w!("en-US"))
        } else {
            match resolve_language(language) {
                Language::ZhCn => (1u8, w!("zh-CN")),
                Language::ZhTw => (2u8, w!("zh-TW")),
                Language::JaJp => (3u8, w!("ja-JP")),
                Language::KoKr => (4u8, w!("ko-KR")),
                Language::DeDe => (5u8, w!("de-DE")),
                Language::RuRu => (6u8, w!("ru-RU")),
                _ => (0u8, w!("en-US")),
            }
        };
        let key = TextFormatKey {
            is_icon,
            locale_id,
            weight: weight.0,
            size_tenths: (size * 10.0).round() as u16,
            align: align.0,
            valign: valign.0,
            wrap,
        };
        if let Some((_, existing)) = self
            .text_format_cache
            .borrow()
            .iter()
            .find(|(k, _)| *k == key)
        {
            return Ok(existing.clone());
        }
        let font_family = if is_icon {
            self.icon_font
        } else {
            w!("Segoe UI Variable Text")
        };
        let format = unsafe {
            let fmt = self.dwrite_factory.CreateTextFormat(
                font_family,
                None,
                weight,
                DWRITE_FONT_STYLE_NORMAL,
                DWRITE_FONT_STRETCH_NORMAL,
                size,
                locale,
            )?;
            fmt.SetTextAlignment(align)?;
            fmt.SetParagraphAlignment(valign)?;
            fmt.SetWordWrapping(if wrap {
                DWRITE_WORD_WRAPPING_WRAP
            } else {
                DWRITE_WORD_WRAPPING_NO_WRAP
            })?;
            fmt
        };
        self.text_format_cache
            .borrow_mut()
            .push((key, format.clone()));
        Ok(format)
    }
}

#[allow(clippy::too_many_arguments)]
pub unsafe fn draw_ui_text(
    ctx: &RenderContext,
    rt: &ID2D1HwndRenderTarget,
    language: Language,
    text: &str,
    weight: DWRITE_FONT_WEIGHT,
    size: f32,
    layout: D2D_RECT_F,
    brush: &ID2D1SolidColorBrush,
    align: DWRITE_TEXT_ALIGNMENT,
    valign: DWRITE_PARAGRAPH_ALIGNMENT,
    wrap: bool,
) -> windows::core::Result<()> {
    let text_w: Vec<u16> = text.encode_utf16().collect();
    let format = ctx.get_text_format(false, language, weight, size, align, valign, wrap)?;
    rt.DrawText(
        &text_w,
        &format,
        &layout,
        brush,
        D2D1_DRAW_TEXT_OPTIONS_CLIP,
        DWRITE_MEASURING_MODE_NATURAL,
    );
    Ok(())
}

pub unsafe fn draw_fluent_icon(
    ctx: &RenderContext,
    rt: &ID2D1HwndRenderTarget,
    glyph: &str,
    size: f32,
    layout: D2D_RECT_F,
    brush: &ID2D1SolidColorBrush,
) -> windows::core::Result<()> {
    let text_w: Vec<u16> = glyph.encode_utf16().collect();
    let format = ctx.get_text_format(
        true,
        Language::EnUs,
        DWRITE_FONT_WEIGHT_NORMAL,
        size,
        DWRITE_TEXT_ALIGNMENT_CENTER,
        DWRITE_PARAGRAPH_ALIGNMENT_CENTER,
        false,
    )?;
    rt.SetTextRenderingParams(&ctx.icon_rendering_params);
    rt.DrawText(
        &text_w,
        &format,
        &layout,
        brush,
        D2D1_DRAW_TEXT_OPTIONS_CLIP | D2D1_DRAW_TEXT_OPTIONS_NO_SNAP,
        DWRITE_MEASURING_MODE_NATURAL,
    );
    rt.SetTextRenderingParams(&ctx.text_rendering_params);
    Ok(())
}

pub fn rgba(r: u8, g: u8, b: u8, a: f32) -> D2D1_COLOR_F {
    D2D1_COLOR_F {
        r: r as f32 / 255.0,
        g: g as f32 / 255.0,
        b: b as f32 / 255.0,
        a,
    }
}

pub fn rgb_hex(rgb: u32, a: f32) -> D2D1_COLOR_F {
    let r = ((rgb >> 16) & 0xFF) as u8;
    let g = ((rgb >> 8) & 0xFF) as u8;
    let b = (rgb & 0xFF) as u8;
    rgba(r, g, b, a)
}

pub fn query_is_dark_taskbar() -> bool {
    unsafe {
        let mut key = HKEY::default();
        if RegOpenKeyExW(
            HKEY_CURRENT_USER,
            w!("Software\\Microsoft\\Windows\\CurrentVersion\\Themes\\Personalize"),
            0,
            KEY_READ,
            &mut key,
        )
        .is_err()
        {
            return true;
        }
        let mut value = 0u32;
        let mut size = std::mem::size_of::<u32>() as u32;
        let mut val_type = REG_VALUE_TYPE::default();
        let status = RegQueryValueExW(
            key,
            w!("SystemUsesLightTheme"),
            None,
            Some(&mut val_type),
            Some(&mut value as *mut _ as *mut u8),
            Some(&mut size),
        );
        let _ = RegCloseKey(key);
        if status.is_ok() {
            value == 0
        } else {
            true
        }
    }
}

pub fn query_is_dark_apps() -> bool {
    unsafe {
        let mut key = HKEY::default();
        if RegOpenKeyExW(
            HKEY_CURRENT_USER,
            w!("Software\\Microsoft\\Windows\\CurrentVersion\\Themes\\Personalize"),
            0,
            KEY_READ,
            &mut key,
        )
        .is_err()
        {
            return true;
        }
        let mut value = 0u32;
        let mut size = std::mem::size_of::<u32>() as u32;
        let mut val_type = REG_VALUE_TYPE::default();
        let status = RegQueryValueExW(
            key,
            w!("AppsUseLightTheme"),
            None,
            Some(&mut val_type),
            Some(&mut value as *mut _ as *mut u8),
            Some(&mut size),
        );
        let _ = RegCloseKey(key);
        if status.is_ok() {
            value == 0
        } else {
            true
        }
    }
}

pub fn accent_color_for_percent(
    percent: u8,
    warning_pct: u8,
    danger_pct: u8,
    dark_mode: bool,
) -> D2D1_COLOR_F {
    if percent >= danger_pct {
        if dark_mode {
            rgba(255, 107, 107, 1.0)
        } else {
            rgba(209, 52, 56, 1.0)
        }
    } else if percent >= warning_pct {
        if dark_mode {
            rgba(252, 196, 60, 1.0)
        } else {
            rgba(202, 138, 4, 1.0)
        }
    } else if dark_mode {
        rgba(96, 205, 255, 1.0)
    } else {
        rgba(0, 103, 192, 1.0)
    }
}
