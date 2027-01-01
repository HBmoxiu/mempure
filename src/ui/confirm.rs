use crate::config::Language;
use crate::render::{draw_ui_text, rgba, RenderContext};
use std::mem::size_of;
use std::sync::Once;
use windows::core::{w, PCWSTR};
use windows::Win32::Foundation::{HINSTANCE, HWND, LPARAM, LRESULT, POINT, RECT, WPARAM};
use windows::Win32::Graphics::Direct2D::Common::{
    D2D1_ALPHA_MODE_PREMULTIPLIED, D2D1_COLOR_F, D2D1_PIXEL_FORMAT, D2D_POINT_2F, D2D_RECT_F,
    D2D_SIZE_U,
};
use windows::Win32::Graphics::Direct2D::{
    ID2D1HwndRenderTarget, D2D1_ANTIALIAS_MODE_PER_PRIMITIVE, D2D1_ELLIPSE,
    D2D1_HWND_RENDER_TARGET_PROPERTIES, D2D1_PRESENT_OPTIONS_IMMEDIATELY,
    D2D1_RENDER_TARGET_PROPERTIES, D2D1_RENDER_TARGET_TYPE_SOFTWARE, D2D1_ROUNDED_RECT,
    D2D1_TEXT_ANTIALIAS_MODE_GRAYSCALE,
};
use windows::Win32::Graphics::DirectWrite::{
    DWRITE_FONT_WEIGHT_BOLD, DWRITE_FONT_WEIGHT_MEDIUM, DWRITE_FONT_WEIGHT_NORMAL,
    DWRITE_PARAGRAPH_ALIGNMENT_CENTER, DWRITE_PARAGRAPH_ALIGNMENT_NEAR,
    DWRITE_TEXT_ALIGNMENT_CENTER, DWRITE_TEXT_ALIGNMENT_LEADING, DWRITE_TEXT_METRICS,
};
use windows::Win32::Graphics::Dwm::{
    DwmExtendFrameIntoClientArea, DwmSetWindowAttribute, DWMSBT_MAINWINDOW, DWMWCP_ROUND,
    DWMWA_SYSTEMBACKDROP_TYPE, DWMWA_USE_IMMERSIVE_DARK_MODE, DWMWA_WINDOW_CORNER_PREFERENCE,
};
use windows::Win32::Graphics::Dxgi::Common::DXGI_FORMAT_B8G8R8A8_UNORM;
use windows::Win32::Graphics::Gdi::{
    BeginPaint, EndPaint, GetMonitorInfoW, InvalidateRect, MonitorFromPoint, HBRUSH, MONITORINFO,
    MONITOR_DEFAULTTONEAREST, PAINTSTRUCT,
};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::ProcessStatus::EmptyWorkingSet;
use windows::Win32::System::Threading::GetCurrentProcess;
use windows::Win32::UI::Controls::MARGINS;
use windows::Win32::UI::HiDpi::{AdjustWindowRectExForDpi, GetDpiForWindow};
use windows::Win32::UI::Input::KeyboardAndMouse::{
    EnableWindow, VK_ESCAPE, VK_LEFT, VK_RETURN, VK_RIGHT, VK_SPACE, VK_TAB,
};
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DestroyWindow, DispatchMessageW, GetClientRect, GetCursorPos,
    GetMessageW, GetWindowLongPtrW, GetWindowRect, IsWindowVisible, LoadCursorW, LoadIconW,
    PostQuitMessage, RegisterClassW, SetCursor, SetForegroundWindow, SetWindowLongPtrW,
    SetWindowPos, ShowWindow, TranslateMessage, GWLP_USERDATA, HTCLIENT, HWND_TOPMOST, IDC_ARROW,
    IDC_HAND, MSG, SWP_NOZORDER, SW_SHOW, WM_CLOSE, WM_DPICHANGED, WM_ERASEBKGND, WM_KEYDOWN,
    WM_LBUTTONDOWN, WM_LBUTTONUP, WM_MOUSEMOVE, WM_PAINT, WM_SETCURSOR, WNDCLASSW, WS_CAPTION,
    WS_CLIPCHILDREN, WS_EX_DLGMODALFRAME, WS_EX_TOPMOST, WS_OVERLAPPED, WS_SYSMENU,
};

const CONFIRM_CLASS_NAME: PCWSTR = w!("MemPure_ConfirmDialog");
const DIALOG_WIDTH_DIP: f32 = 384.0;
const BODY_WIDTH_DIP: f32 = 296.0;
const FOOTER_HEIGHT_DIP: f32 = 56.0;
const BUTTON_WIDTH_DIP: f32 = 84.0;
const BUTTON_HEIGHT_DIP: f32 = 28.0;
const D2DERR_RECREATE_TARGET: i32 = 0x8899_000Cu32 as i32;

static REGISTER_CLASS_ONCE: Once = Once::new();

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ConfirmKind {
    Question,
    Warning,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ConfirmButton {
    Yes,
    No,
}

pub struct ConfirmDialogOptions<'a> {
    pub owner: Option<HWND>,
    pub language: Language,
    pub title: &'a str,
    pub body: &'a str,
    pub yes_label: &'a str,
    pub no_label: &'a str,
    pub kind: ConfirmKind,
    pub default_yes: bool,
    pub dark_mode: bool,
}

struct ConfirmState {
    ctx: RenderContext,
    render_target: Option<ID2D1HwndRenderTarget>,
    has_backdrop: bool,
    dpi: u32,
    height_dip: f32,
    language: Language,
    body: String,
    yes_label: String,
    no_label: String,
    kind: ConfirmKind,
    default_yes: bool,
    dark_mode: bool,
    hover: Option<ConfirmButton>,
    pressed: Option<ConfirmButton>,
    focused: ConfirmButton,
    focus_visible: bool,
    done: bool,
    result: bool,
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

fn yes_button_rect(height_dip: f32) -> D2D_RECT_F {
    rect(
        DIALOG_WIDTH_DIP - 196.0,
        height_dip - 42.0,
        BUTTON_WIDTH_DIP,
        BUTTON_HEIGHT_DIP,
    )
}

fn no_button_rect(height_dip: f32) -> D2D_RECT_F {
    rect(
        DIALOG_WIDTH_DIP - 102.0,
        height_dip - 42.0,
        BUTTON_WIDTH_DIP,
        BUTTON_HEIGHT_DIP,
    )
}

fn hit_test_buttons(height_dip: f32, x_dip: f32, y_dip: f32) -> Option<ConfirmButton> {
    if point_in_rect(x_dip, y_dip, &yes_button_rect(height_dip)) {
        Some(ConfirmButton::Yes)
    } else if point_in_rect(x_dip, y_dip, &no_button_rect(height_dip)) {
        Some(ConfirmButton::No)
    } else {
        None
    }
}

fn measure_dialog_height_dip(ctx: &RenderContext, language: Language, body: &str) -> f32 {
    let text_w: Vec<u16> = body.encode_utf16().collect();
    let measured_h = unsafe {
        let Ok(format) = ctx.get_text_format(
            false,
            language,
            DWRITE_FONT_WEIGHT_NORMAL,
            14.0,
            DWRITE_TEXT_ALIGNMENT_LEADING,
            DWRITE_PARAGRAPH_ALIGNMENT_NEAR,
            true,
        ) else {
            return 168.0;
        };
        let Ok(layout) =
            ctx.dwrite_factory
                .CreateTextLayout(&text_w, &format, BODY_WIDTH_DIP, 400.0)
        else {
            return 168.0;
        };
        let mut metrics = DWRITE_TEXT_METRICS::default();
        if layout.GetMetrics(&mut metrics).is_ok() {
            metrics.height
        } else {
            48.0
        }
    };
    (22.0 + measured_h.max(36.0) + 24.0 + FOOTER_HEIGHT_DIP).clamp(144.0, 320.0)
}

fn ensure_class_registered() -> Result<HINSTANCE, String> {
    let hinstance: HINSTANCE = unsafe {
        GetModuleHandleW(None)
            .map_err(|e| format!("GetModuleHandleW failed: {e}"))?
            .into()
    };
    let mut reg_ok = true;
    REGISTER_CLASS_ONCE.call_once(|| {
        let wc = WNDCLASSW {
            lpfnWndProc: Some(confirm_wnd_proc),
            hInstance: hinstance,
            lpszClassName: CONFIRM_CLASS_NAME,
            hIcon: unsafe { LoadIconW(hinstance, PCWSTR(1 as *const u16)).unwrap_or_default() },
            hCursor: unsafe { LoadCursorW(None, IDC_ARROW).unwrap_or_default() },
            hbrBackground: HBRUSH::default(),
            ..Default::default()
        };
        if unsafe { RegisterClassW(&wc) } == 0 {
            reg_ok = false;
        }
    });
    if !reg_ok {
        return Err("RegisterClassW(confirm) failed".to_string());
    }
    Ok(hinstance)
}

fn apply_dwm_mica(hwnd: HWND, dark_mode: bool) -> bool {
    unsafe {
        let margins = MARGINS {
            cxLeftWidth: -1,
            cxRightWidth: -1,
            cyTopHeight: -1,
            cyBottomHeight: -1,
        };
        let _ = DwmExtendFrameIntoClientArea(hwnd, &margins);

        let dark_val: i32 = if dark_mode { 1 } else { 0 };
        let _ = DwmSetWindowAttribute(
            hwnd,
            DWMWA_USE_IMMERSIVE_DARK_MODE,
            &dark_val as *const _ as *const _,
            size_of::<i32>() as u32,
        );

        let corner = DWMWCP_ROUND;
        let _ = DwmSetWindowAttribute(
            hwnd,
            DWMWA_WINDOW_CORNER_PREFERENCE,
            &corner as *const _ as *const _,
            size_of::<i32>() as u32,
        );

        let backdrop = DWMSBT_MAINWINDOW;
        DwmSetWindowAttribute(
            hwnd,
            DWMWA_SYSTEMBACKDROP_TYPE,
            &backdrop as *const _ as *const _,
            size_of::<i32>() as u32,
        )
        .is_ok()
    }
}

fn position_dialog_centered(hwnd: HWND, owner: Option<HWND>, height_dip: f32) -> u32 {
    unsafe {
        let dpi = GetDpiForWindow(hwnd).max(96);
        let scale = dpi as f32 / 96.0;
        let client_w = (DIALOG_WIDTH_DIP * scale).round() as i32;
        let client_h = (height_dip * scale).round() as i32;
        let mut rc = RECT {
            left: 0,
            top: 0,
            right: client_w,
            bottom: client_h,
        };
        let style = WS_OVERLAPPED | WS_CAPTION | WS_SYSMENU | WS_CLIPCHILDREN;
        let ex_style = WS_EX_DLGMODALFRAME | WS_EX_TOPMOST;
        let _ = AdjustWindowRectExForDpi(&mut rc, style, false, ex_style, dpi);
        let win_w = rc.right - rc.left;
        let win_h = rc.bottom - rc.top;

        let mut pt = POINT::default();
        let _ = GetCursorPos(&mut pt);
        let mut anchor_rc: Option<RECT> = None;
        if let Some(oh) = owner {
            if IsWindowVisible(oh).as_bool() {
                let mut or = RECT::default();
                if GetWindowRect(oh, &mut or).is_ok() {
                    pt.x = (or.left + or.right) / 2;
                    pt.y = (or.top + or.bottom) / 2;
                    anchor_rc = Some(or);
                }
            }
        }

        let monitor = MonitorFromPoint(pt, MONITOR_DEFAULTTONEAREST);
        let mut mi = MONITORINFO {
            cbSize: size_of::<MONITORINFO>() as u32,
            ..Default::default()
        };
        if GetMonitorInfoW(monitor, &mut mi).as_bool() {
            let work = mi.rcWork;
            let (mut x, mut y) = if let Some(ar) = anchor_rc {
                (
                    ar.left + ((ar.right - ar.left) - win_w) / 2,
                    ar.top + ((ar.bottom - ar.top) - win_h) / 2,
                )
            } else {
                (
                    work.left + ((work.right - work.left) - win_w) / 2,
                    work.top + ((work.bottom - work.top) - win_h) / 2,
                )
            };
            x = x.clamp(work.left, (work.right - win_w).max(work.left));
            y = y.clamp(work.top, (work.bottom - win_h).max(work.top));
            let _ = SetWindowPos(hwnd, HWND_TOPMOST, x, y, win_w, win_h, SWP_NOZORDER);
        } else {
            let _ = SetWindowPos(hwnd, HWND_TOPMOST, 0, 0, win_w, win_h, SWP_NOZORDER);
        }
        dpi
    }
}

fn create_confirm_window(
    ctx: &RenderContext,
    opts: &ConfirmDialogOptions<'_>,
) -> Result<(HWND, ConfirmState), String> {
    let hinstance = ensure_class_registered()?;
    let height_dip = measure_dialog_height_dip(ctx, opts.language, opts.body);
    let title_w: Vec<u16> = opts.title.encode_utf16().chain(std::iter::once(0)).collect();
    let style = WS_OVERLAPPED | WS_CAPTION | WS_SYSMENU | WS_CLIPCHILDREN;
    let ex_style = WS_EX_DLGMODALFRAME | WS_EX_TOPMOST;
    let hwnd = unsafe {
        CreateWindowExW(
            ex_style,
            CONFIRM_CLASS_NAME,
            PCWSTR(title_w.as_ptr()),
            style,
            0,
            0,
            DIALOG_WIDTH_DIP as i32,
            height_dip as i32,
            opts.owner.unwrap_or_default(),
            None,
            hinstance,
            None,
        )
        .map_err(|e| format!("CreateWindowExW(confirm) failed: {e}"))?
    };

    let has_backdrop = apply_dwm_mica(hwnd, opts.dark_mode);
    let dpi = position_dialog_centered(hwnd, opts.owner, height_dip);
    let state = ConfirmState {
        ctx: ctx.clone(),
        render_target: None,
        has_backdrop,
        dpi,
        height_dip,
        language: opts.language,
        body: opts.body.to_string(),
        yes_label: opts.yes_label.to_string(),
        no_label: opts.no_label.to_string(),
        kind: opts.kind,
        default_yes: opts.default_yes,
        dark_mode: opts.dark_mode,
        hover: None,
        pressed: None,
        focused: if opts.default_yes {
            ConfirmButton::Yes
        } else {
            ConfirmButton::No
        },
        focus_visible: false,
        done: false,
        result: false,
    };
    Ok((hwnd, state))
}

pub fn show_confirm_dialog(ctx: &RenderContext, opts: &ConfirmDialogOptions<'_>) -> bool {
    let Ok((hwnd, mut state)) = create_confirm_window(ctx, opts) else {
        return false;
    };

    let disabled_owner = opts.owner.filter(|oh| !oh.0.is_null());
    unsafe {
        if let Some(oh) = disabled_owner {
            let _ = EnableWindow(oh, false);
        }
        SetWindowLongPtrW(hwnd, GWLP_USERDATA, &mut state as *mut ConfirmState as isize);
        let _ = ShowWindow(hwnd, SW_SHOW);
        let _ = SetForegroundWindow(hwnd);
        let _ = InvalidateRect(hwnd, None, false);

        let mut msg = MSG::default();
        while !state.done {
            let ret = GetMessageW(&mut msg, None, 0, 0);
            if ret.0 <= 0 {
                if ret.0 == 0 {
                    PostQuitMessage(msg.wParam.0 as i32);
                }
                state.result = false;
                break;
            }
            let _ = TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }

        SetWindowLongPtrW(hwnd, GWLP_USERDATA, 0);
        state.render_target = None;
        let _ = DestroyWindow(hwnd);
        if let Some(oh) = disabled_owner {
            let _ = EnableWindow(oh, true);
            let _ = SetForegroundWindow(oh);
        }
        let _ = EmptyWorkingSet(GetCurrentProcess());
    }

    state.result
}

impl ConfirmState {
    fn ensure_render_target(&mut self, hwnd: HWND) -> Result<ID2D1HwndRenderTarget, String> {
        if let Some(rt) = &self.render_target {
            return Ok(rt.clone());
        }
        let mut rc = RECT::default();
        unsafe {
            let _ = GetClientRect(hwnd, &mut rc);
        }
        let w = (rc.right - rc.left).max(1) as u32;
        let h = (rc.bottom - rc.top).max(1) as u32;
        let dpi = unsafe { GetDpiForWindow(hwnd).max(96) };
        self.dpi = dpi;

        let rt_props = D2D1_RENDER_TARGET_PROPERTIES {
            r#type: D2D1_RENDER_TARGET_TYPE_SOFTWARE,
            pixelFormat: D2D1_PIXEL_FORMAT {
                format: DXGI_FORMAT_B8G8R8A8_UNORM,
                alphaMode: D2D1_ALPHA_MODE_PREMULTIPLIED,
            },
            dpiX: dpi as f32,
            dpiY: dpi as f32,
            ..Default::default()
        };
        let hwnd_props = D2D1_HWND_RENDER_TARGET_PROPERTIES {
            hwnd,
            pixelSize: D2D_SIZE_U {
                width: w,
                height: h,
            },
            presentOptions: D2D1_PRESENT_OPTIONS_IMMEDIATELY,
        };
        let rt = unsafe {
            self.ctx
                .d2d_factory
                .CreateHwndRenderTarget(&rt_props, &hwnd_props)
                .map_err(|e| format!("CreateHwndRenderTarget(confirm) failed: {e}"))?
        };
        self.render_target = Some(rt.clone());
        Ok(rt)
    }

    fn sync_render_target_size(&mut self, width_px: u32, height_px: u32, dpi: u32) {
        self.dpi = dpi.max(96);
        if let Some(rt) = &self.render_target {
            unsafe {
                let _ = rt.Resize(&D2D_SIZE_U {
                    width: width_px.max(1),
                    height: height_px.max(1),
                });
                rt.SetDpi(self.dpi as f32, self.dpi as f32);
            }
        }
    }

    fn paint(&mut self, hwnd: HWND) {
        let Ok(rt) = self.ensure_render_target(hwnd) else {
            return;
        };
        if let Err(err) = paint_confirm(self, &rt) {
            if err.code().0 == D2DERR_RECREATE_TARGET {
                self.render_target = None;
            }
        }
    }

    fn finish(&mut self, accepted: bool) {
        self.result = accepted;
        self.done = true;
    }
}

struct Palette {
    clear_bg: D2D1_COLOR_F,
    footer_bg: D2D1_COLOR_F,
    divider: D2D1_COLOR_F,
    text_primary: D2D1_COLOR_F,
    btn_bg: D2D1_COLOR_F,
    btn_hover: D2D1_COLOR_F,
    accent: D2D1_COLOR_F,
    badge_bg: D2D1_COLOR_F,
    badge_fg: D2D1_COLOR_F,
}

impl Palette {
    fn for_state(dark: bool, has_backdrop: bool, kind: ConfirmKind) -> Self {
        let (badge_bg, badge_fg) = match (kind, dark) {
            (ConfirmKind::Warning, true) => (rgba(255, 179, 64, 0.22), rgba(255, 196, 86, 1.0)),
            (ConfirmKind::Warning, false) => (rgba(217, 119, 6, 0.16), rgba(180, 83, 9, 1.0)),
            (ConfirmKind::Question, true) => (rgba(96, 205, 255, 0.20), rgba(96, 205, 255, 1.0)),
            (ConfirmKind::Question, false) => (rgba(0, 103, 192, 0.14), rgba(0, 103, 192, 1.0)),
        };

        if dark {
            Self {
                clear_bg: if has_backdrop {
                    rgba(26, 26, 30, 0.36)
                } else {
                    rgba(32, 32, 36, 1.0)
                },
                footer_bg: rgba(0, 0, 0, 0.22),
                divider: rgba(255, 255, 255, 0.08),
                text_primary: rgba(255, 255, 255, 1.0),
                btn_bg: rgba(255, 255, 255, 0.09),
                btn_hover: rgba(255, 255, 255, 0.16),
                accent: rgba(96, 205, 255, 0.95),
                badge_bg,
                badge_fg,
            }
        } else {
            Self {
                clear_bg: if has_backdrop {
                    rgba(245, 246, 249, 0.42)
                } else {
                    rgba(243, 244, 247, 1.0)
                },
                footer_bg: rgba(0, 0, 0, 0.045),
                divider: rgba(0, 0, 0, 0.08),
                text_primary: rgba(22, 24, 28, 0.96),
                btn_bg: rgba(0, 0, 0, 0.06),
                btn_hover: rgba(0, 0, 0, 0.12),
                accent: rgba(0, 103, 192, 0.96),
                badge_bg,
                badge_fg,
            }
        }
    }
}

fn paint_confirm(state: &ConfirmState, rt: &ID2D1HwndRenderTarget) -> windows::core::Result<()> {
    let pal = Palette::for_state(state.dark_mode, state.has_backdrop, state.kind);
    let h = state.height_dip;
    let footer_top = h - FOOTER_HEIGHT_DIP;

    unsafe {
        rt.SetAntialiasMode(D2D1_ANTIALIAS_MODE_PER_PRIMITIVE);
        rt.SetTextAntialiasMode(D2D1_TEXT_ANTIALIAS_MODE_GRAYSCALE);
        rt.SetTextRenderingParams(&state.ctx.text_rendering_params);
        rt.BeginDraw();
        rt.Clear(Some(&pal.clear_bg));

        // Left circular status badge (? / !)
        let badge_cx = 36.0;
        let badge_cy = 38.0;
        let badge_bg = rt.CreateSolidColorBrush(&pal.badge_bg, None)?;
        rt.FillEllipse(
            &D2D1_ELLIPSE {
                point: D2D_POINT_2F {
                    x: badge_cx,
                    y: badge_cy,
                },
                radiusX: 16.0,
                radiusY: 16.0,
            },
            &badge_bg,
        );
        let badge_fg = rt.CreateSolidColorBrush(&pal.badge_fg, None)?;
        let glyph = match state.kind {
            ConfirmKind::Question => "?",
            ConfirmKind::Warning => "!",
        };
        draw_ui_text(
            &state.ctx,
            rt,
            state.language,
            glyph,
            DWRITE_FONT_WEIGHT_BOLD,
            17.0,
            rect(badge_cx - 16.0, badge_cy - 16.0, 32.0, 32.0),
            &badge_fg,
            DWRITE_TEXT_ALIGNMENT_CENTER,
            DWRITE_PARAGRAPH_ALIGNMENT_CENTER,
            false,
        )?;

        // Body message
        let text_pri = rt.CreateSolidColorBrush(&pal.text_primary, None)?;
        draw_ui_text(
            &state.ctx,
            rt,
            state.language,
            &state.body,
            DWRITE_FONT_WEIGHT_NORMAL,
            14.0,
            rect(68.0, 22.0, BODY_WIDTH_DIP, (footer_top - 38.0).max(36.0)),
            &text_pri,
            DWRITE_TEXT_ALIGNMENT_LEADING,
            DWRITE_PARAGRAPH_ALIGNMENT_NEAR,
            true,
        )?;

        // Bottom footer strip + divider
        let footer_brush = rt.CreateSolidColorBrush(&pal.footer_bg, None)?;
        rt.FillRectangle(&rect(0.0, footer_top, DIALOG_WIDTH_DIP, FOOTER_HEIGHT_DIP), &footer_brush);
        let div_brush = rt.CreateSolidColorBrush(&pal.divider, None)?;
        rt.DrawLine(
            D2D_POINT_2F {
                x: 0.0,
                y: footer_top,
            },
            D2D_POINT_2F {
                x: DIALOG_WIDTH_DIP,
                y: footer_top,
            },
            &div_brush,
            1.0,
            None,
        );

        let yes_r = yes_button_rect(h);
        let no_r = no_button_rect(h);
        draw_button(
            &state.ctx,
            rt,
            state.language,
            &pal,
            yes_r,
            &state.yes_label,
            state.hover == Some(ConfirmButton::Yes),
            state.default_yes,
        )?;
        draw_button(
            &state.ctx,
            rt,
            state.language,
            &pal,
            no_r,
            &state.no_label,
            state.hover == Some(ConfirmButton::No),
            !state.default_yes,
        )?;

        if state.focus_visible {
            let fr = match state.focused {
                ConfirmButton::Yes => yes_r,
                ConfirmButton::No => no_r,
            };
            let ring = D2D1_ROUNDED_RECT {
                rect: D2D_RECT_F {
                    left: fr.left - 2.0,
                    top: fr.top - 2.0,
                    right: fr.right + 2.0,
                    bottom: fr.bottom + 2.0,
                },
                radiusX: 7.0,
                radiusY: 7.0,
            };
            let accent_brush = rt.CreateSolidColorBrush(&pal.accent, None)?;
            rt.DrawRoundedRectangle(&ring, &accent_brush, 1.8, None);
        }

        rt.EndDraw(None, None)
    }
}

#[allow(clippy::too_many_arguments)]
unsafe fn draw_button(
    ctx: &RenderContext,
    rt: &ID2D1HwndRenderTarget,
    language: Language,
    pal: &Palette,
    r: D2D_RECT_F,
    label: &str,
    hovered: bool,
    primary: bool,
) -> windows::core::Result<()> {
    let bg = if primary {
        if hovered {
            rgba(24, 140, 228, 0.98)
        } else {
            rgba(0, 120, 212, 0.95)
        }
    } else if hovered {
        pal.btn_hover
    } else {
        pal.btn_bg
    };
    let bg_brush = rt.CreateSolidColorBrush(&bg, None)?;
    rt.FillRoundedRectangle(
        &D2D1_ROUNDED_RECT {
            rect: r,
            radiusX: 6.0,
            radiusY: 6.0,
        },
        &bg_brush,
    );
    let fg = if primary {
        rgba(255, 255, 255, 1.0)
    } else {
        pal.text_primary
    };
    let fg_brush = rt.CreateSolidColorBrush(&fg, None)?;
    draw_ui_text(
        ctx,
        rt,
        language,
        label,
        if primary {
            DWRITE_FONT_WEIGHT_MEDIUM
        } else {
            DWRITE_FONT_WEIGHT_NORMAL
        },
        13.5,
        r,
        &fg_brush,
        DWRITE_TEXT_ALIGNMENT_CENTER,
        DWRITE_PARAGRAPH_ALIGNMENT_CENTER,
        false,
    )
}

fn loword(val: usize) -> i16 {
    (val & 0xFFFF) as u16 as i16
}

fn hiword(val: usize) -> i16 {
    ((val >> 16) & 0xFFFF) as u16 as i16
}

unsafe fn state_ptr<'a>(hwnd: HWND) -> Option<&'a mut ConfirmState> {
    let ptr = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *mut ConfirmState;
    if ptr.is_null() {
        None
    } else {
        Some(&mut *ptr)
    }
}

unsafe extern "system" fn confirm_wnd_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    let Some(state) = state_ptr(hwnd) else {
        return DefWindowProcW(hwnd, msg, wparam, lparam);
    };

    match msg {
        WM_ERASEBKGND => LRESULT(1),
        WM_SETCURSOR => {
            if (lparam.0 & 0xFFFF) as u32 == HTCLIENT {
                let cursor_id = if state.hover.is_some() {
                    IDC_HAND
                } else {
                    IDC_ARROW
                };
                if let Ok(cur) = LoadCursorW(None, cursor_id) {
                    SetCursor(cur);
                }
                return LRESULT(1);
            }
            DefWindowProcW(hwnd, msg, wparam, lparam)
        }
        WM_PAINT => {
            let mut ps = PAINTSTRUCT::default();
            let _ = BeginPaint(hwnd, &mut ps);
            state.paint(hwnd);
            let _ = EndPaint(hwnd, &ps);
            LRESULT(0)
        }
        WM_MOUSEMOVE => {
            let x_px = loword(lparam.0 as usize) as f32;
            let y_px = hiword(lparam.0 as usize) as f32;
            let scale = state.dpi.max(96) as f32 / 96.0;
            let new_hover = hit_test_buttons(state.height_dip, x_px / scale, y_px / scale);
            if new_hover != state.hover {
                state.hover = new_hover;
                let _ = InvalidateRect(hwnd, None, false);
            }
            LRESULT(0)
        }
        WM_LBUTTONDOWN => {
            let x_px = loword(lparam.0 as usize) as f32;
            let y_px = hiword(lparam.0 as usize) as f32;
            let scale = state.dpi.max(96) as f32 / 96.0;
            let hit = hit_test_buttons(state.height_dip, x_px / scale, y_px / scale);
            state.pressed = hit;
            if let Some(btn) = hit {
                state.focused = btn;
                state.focus_visible = false;
                let _ = InvalidateRect(hwnd, None, false);
            }
            LRESULT(0)
        }
        WM_LBUTTONUP => {
            let x_px = loword(lparam.0 as usize) as f32;
            let y_px = hiword(lparam.0 as usize) as f32;
            let scale = state.dpi.max(96) as f32 / 96.0;
            let hit = hit_test_buttons(state.height_dip, x_px / scale, y_px / scale);
            let pressed = state.pressed.take();
            if let (Some(btn), true) = (hit, hit == pressed) {
                state.finish(btn == ConfirmButton::Yes);
            }
            LRESULT(0)
        }
        WM_KEYDOWN => {
            let vk = wparam.0 as u16;
            if vk == VK_ESCAPE.0 {
                state.finish(false);
                return LRESULT(0);
            }
            if vk == VK_TAB.0 || vk == VK_LEFT.0 || vk == VK_RIGHT.0 {
                state.focused = match state.focused {
                    ConfirmButton::Yes => ConfirmButton::No,
                    ConfirmButton::No => ConfirmButton::Yes,
                };
                state.focus_visible = true;
                let _ = InvalidateRect(hwnd, None, false);
                return LRESULT(0);
            }
            if vk == VK_RETURN.0 || vk == VK_SPACE.0 {
                state.finish(state.focused == ConfirmButton::Yes);
                return LRESULT(0);
            }
            DefWindowProcW(hwnd, msg, wparam, lparam)
        }
        WM_CLOSE => {
            state.finish(false);
            LRESULT(0)
        }
        WM_DPICHANGED => {
            let new_dpi = ((wparam.0 & 0xFFFF) as u32).max(96);
            let suggested = &*(lparam.0 as *const RECT);
            let scale = new_dpi as f32 / 96.0;
            let client_w = (DIALOG_WIDTH_DIP * scale).round() as i32;
            let client_h = (state.height_dip * scale).round() as i32;
            let mut rc = RECT {
                left: 0,
                top: 0,
                right: client_w,
                bottom: client_h,
            };
            let style = WS_OVERLAPPED | WS_CAPTION | WS_SYSMENU | WS_CLIPCHILDREN;
            let ex_style = WS_EX_DLGMODALFRAME | WS_EX_TOPMOST;
            let _ = AdjustWindowRectExForDpi(&mut rc, style, false, ex_style, new_dpi);
            let _ = SetWindowPos(
                hwnd,
                HWND_TOPMOST,
                suggested.left,
                suggested.top,
                rc.right - rc.left,
                rc.bottom - rc.top,
                SWP_NOZORDER,
            );
            state.sync_render_target_size(client_w as u32, client_h as u32, new_dpi);
            let _ = InvalidateRect(hwnd, None, false);
            LRESULT(0)
        }
        _ => DefWindowProcW(hwnd, msg, wparam, lparam),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use windows::Win32::System::Com::{CoInitializeEx, COINIT_APARTMENTTHREADED};

    #[test]
    fn confirm_dialog_create_paint_destroy_dark_and_light_does_not_crash() {
        unsafe {
            let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
            let ctx = RenderContext::new().expect("RenderContext::new");
            for dark in [true, false] {
                for (kind, default_yes, body) in [
                    (ConfirmKind::Question, true, "确定要立即清理所选内存区域吗？"),
                    (
                        ConfirmKind::Warning,
                        false,
                        "启用「备用列表*」会清空 Windows 预加载的程序与文件缓存。\n\n可能导致切换软件、打开文件或玩游戏时出现短暂卡顿或掉帧。\n\n确定要启用吗？",
                    ),
                ] {
                    let opts = ConfirmDialogOptions {
                        owner: None,
                        language: Language::ZhCn,
                        title: "MemPure",
                        body,
                        yes_label: "确认",
                        no_label: "取消",
                        kind,
                        default_yes,
                        dark_mode: dark,
                    };
                    let (hwnd, mut state) =
                        create_confirm_window(&ctx, &opts).expect("create_confirm_window");
                    assert!(state.height_dip >= 144.0 && state.height_dip <= 320.0);
                    assert_eq!(
                        hit_test_buttons(
                            state.height_dip,
                            DIALOG_WIDTH_DIP - 150.0,
                            state.height_dip - 28.0
                        ),
                        Some(ConfirmButton::Yes)
                    );
                    assert_eq!(
                        hit_test_buttons(
                            state.height_dip,
                            DIALOG_WIDTH_DIP - 60.0,
                            state.height_dip - 28.0
                        ),
                        Some(ConfirmButton::No)
                    );
                    state.paint(hwnd);
                    state.render_target = None;
                    let _ = DestroyWindow(hwnd);
                }
            }
        }
    }
}
