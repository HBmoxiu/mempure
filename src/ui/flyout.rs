use crate::render::flyout_paint::{
    paint_flyout, FlyoutPaintTarget, PaintState, FLYOUT_HEIGHT_DIP, FLYOUT_WIDTH_DIP,
};
use crate::render::settings_paint::{
    paint_settings, SettingsPaintState, SETTINGS_HEIGHT_DIP, SETTINGS_WIDTH_DIP,
};
use crate::render::RenderContext;
use crate::ui::settings::SettingsState;
use std::mem::size_of;
use std::time::Instant;
use windows::core::{w, PCWSTR};
use windows::Win32::Foundation::{HINSTANCE, HWND, POINT, RECT};
use windows::Win32::Graphics::Direct2D::Common::{
    D2D1_ALPHA_MODE_PREMULTIPLIED, D2D1_PIXEL_FORMAT, D2D_SIZE_U,
};
use windows::Win32::Graphics::Direct2D::{
    ID2D1HwndRenderTarget, D2D1_HWND_RENDER_TARGET_PROPERTIES, D2D1_PRESENT_OPTIONS_IMMEDIATELY,
    D2D1_RENDER_TARGET_PROPERTIES, D2D1_RENDER_TARGET_TYPE_SOFTWARE,
};
use windows::Win32::Graphics::Dwm::{
    DwmExtendFrameIntoClientArea, DwmFlush, DwmSetWindowAttribute, DWMSBT_TRANSIENTWINDOW,
    DWMWCP_ROUND, DWMWA_CLOAK, DWMWA_SYSTEMBACKDROP_TYPE, DWMWA_TRANSITIONS_FORCEDISABLED,
    DWMWA_USE_IMMERSIVE_DARK_MODE, DWMWA_WINDOW_CORNER_PREFERENCE,
};
use windows::Win32::Graphics::Dxgi::Common::DXGI_FORMAT_B8G8R8A8_UNORM;
use windows::Win32::Graphics::Gdi::{
    GetMonitorInfoW, MonitorFromPoint, MonitorFromWindow, ValidateRect, HBRUSH, HMONITOR,
    MONITORINFO, MONITOR_DEFAULTTONEAREST, MONITOR_DEFAULTTONULL,
};
use windows::Win32::UI::Controls::MARGINS;
use windows::Win32::UI::HiDpi::GetDpiForWindow;
use windows::Win32::UI::Input::KeyboardAndMouse::SetActiveWindow;
use windows::Win32::UI::WindowsAndMessaging::{
    BringWindowToTop, CreateWindowExW, FindWindowW, GetClientRect, GetCursorPos, IsWindowVisible,
    LoadCursorW, LoadIconW, RegisterClassW, SetForegroundWindow, SetWindowPos, ShowWindow,
    HWND_TOPMOST, IDC_ARROW, MONITORINFOF_PRIMARY, SWP_FRAMECHANGED, SWP_NOACTIVATE, SWP_NOMOVE,
    SWP_NOSIZE, SWP_NOZORDER, SW_HIDE, SW_SHOW, WNDCLASSW, WNDPROC, WS_CLIPCHILDREN,
    WS_EX_TOOLWINDOW, WS_EX_TOPMOST, WS_POPUP,
};

pub const FLYOUT_CLASS_NAME: PCWSTR = w!("MemPure_FlyoutWindow");
const D2DERR_RECREATE_TARGET: i32 = 0x8899_000Cu32 as i32;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum FlyoutView {
    #[default]
    Overview,
    Settings,
}

impl FlyoutView {
    pub fn dimensions_dip(self) -> (f32, f32) {
        match self {
            FlyoutView::Overview => (FLYOUT_WIDTH_DIP, FLYOUT_HEIGHT_DIP),
            FlyoutView::Settings => (SETTINGS_WIDTH_DIP, SETTINGS_HEIGHT_DIP),
        }
    }
}

pub enum FlyoutAnim {
    SlideIn {
        start_offset_y: f32,
        started_at: Instant,
        duration_ms: u64,
    },
    SlideOut {
        start_offset_y: f32,
        target_offset_y: f32,
        started_at: Instant,
        duration_ms: u64,
    },
    ResizeHeight {
        start_h: f32,
        target_h: f32,
        started_at: Instant,
        duration_ms: u64,
    },
}

pub struct FlyoutWindow {
    pub hwnd: HWND,
    pub render_target: Option<ID2D1HwndRenderTarget>,
    pub has_backdrop: bool,
    pub view: FlyoutView,
    pub current_height_dip: f32,
    pub current_offset_y_dip: f32,
    pub anim: Option<FlyoutAnim>,
    pub hover: Option<FlyoutPaintTarget>,
    pub pressed: Option<FlyoutPaintTarget>,
    pub settings: SettingsState,
    pub dpi: u32,
}

impl FlyoutWindow {
    pub fn register_class(hinstance: HINSTANCE, wnd_proc: WNDPROC) -> Result<(), String> {
        let wc = WNDCLASSW {
            lpfnWndProc: wnd_proc,
            hInstance: hinstance,
            lpszClassName: FLYOUT_CLASS_NAME,
            hIcon: unsafe { LoadIconW(hinstance, PCWSTR(1 as *const u16)).unwrap_or_default() },
            hCursor: unsafe { LoadCursorW(None, IDC_ARROW).unwrap_or_default() },
            hbrBackground: HBRUSH::default(),
            ..Default::default()
        };
        let atom = unsafe { RegisterClassW(&wc) };
        if atom == 0 {
            return Err("RegisterClassW for flyout failed".to_string());
        }
        Ok(())
    }

    pub fn create(hinstance: HINSTANCE, dark_mode: bool) -> Result<Self, String> {
        let hwnd = unsafe {
            CreateWindowExW(
                WS_EX_TOOLWINDOW | WS_EX_TOPMOST,
                FLYOUT_CLASS_NAME,
                w!("MemPure"),
                WS_POPUP | WS_CLIPCHILDREN,
                0,
                0,
                FLYOUT_WIDTH_DIP as i32,
                FLYOUT_HEIGHT_DIP as i32,
                None,
                None,
                hinstance,
                None,
            )
            .map_err(|e| format!("CreateWindowExW(flyout) failed: {e}"))?
        };

        let dpi = unsafe { GetDpiForWindow(hwnd).max(96) };
        let has_backdrop = apply_dwm_style(hwnd, dark_mode);

        Ok(Self {
            hwnd,
            render_target: None,
            has_backdrop,
            view: FlyoutView::Overview,
            current_height_dip: FLYOUT_HEIGHT_DIP,
            current_offset_y_dip: 0.0,
            anim: None,
            hover: None,
            pressed: None,
            settings: SettingsState::default(),
            dpi,
        })
    }

    fn compute_anchor_rect_for_monitor(
        hwnd: HWND,
        monitor: HMONITOR,
        width_dip: f32,
        height_dip: f32,
        offset_y_dip: f32,
    ) -> Option<(i32, i32, i32, i32, u32)> {
        unsafe {
            let mut mi = MONITORINFO {
                cbSize: size_of::<MONITORINFO>() as u32,
                ..Default::default()
            };
            if !GetMonitorInfoW(monitor, &mut mi).as_bool() {
                return None;
            }
            let dpi = GetDpiForWindow(hwnd).max(96);
            let scale = dpi as f32 / 96.0;
            let w = (width_dip * scale).round() as i32;
            let h = (height_dip * scale).round() as i32;
            let margin = (12.0 * scale).round() as i32;

            let work = mi.rcWork;
            let x = (work.right - w - margin).max(work.left + margin);
            let y = (work.bottom - h - margin).max(work.top + margin)
                + (offset_y_dip * scale).round() as i32;
            Some((x, y, w, h, dpi))
        }
    }

    pub fn compute_anchor_rect_offset(
        hwnd: HWND,
        width_dip: f32,
        height_dip: f32,
        offset_y_dip: f32,
    ) -> Option<(i32, i32, i32, i32, u32)> {
        unsafe {
            let mut pt = POINT::default();
            let _ = GetCursorPos(&mut pt);
            let monitor = MonitorFromPoint(pt, MONITOR_DEFAULTTONEAREST);
            Self::compute_anchor_rect_for_monitor(hwnd, monitor, width_dip, height_dip, offset_y_dip)
        }
    }

    pub fn compute_window_anchor_rect_offset(
        hwnd: HWND,
        width_dip: f32,
        height_dip: f32,
        offset_y_dip: f32,
    ) -> Option<(i32, i32, i32, i32, u32)> {
        unsafe {
            let monitor = MonitorFromWindow(hwnd, MONITOR_DEFAULTTONEAREST);
            Self::compute_anchor_rect_for_monitor(hwnd, monitor, width_dip, height_dip, offset_y_dip)
        }
    }

    pub fn compute_slide_distance_dip(hwnd: HWND, height_dip: f32) -> f32 {
        unsafe {
            let monitor = MonitorFromWindow(hwnd, MONITOR_DEFAULTTONEAREST);
            let mut mi = MONITORINFO {
                cbSize: size_of::<MONITORINFO>() as u32,
                ..Default::default()
            };
            if !GetMonitorInfoW(monitor, &mut mi).as_bool() {
                return height_dip + 12.0;
            }
            let scale = GetDpiForWindow(hwnd).max(96) as f32 / 96.0;
            let probe = POINT {
                x: (mi.rcWork.left + mi.rcWork.right) / 2,
                y: mi.rcMonitor.bottom + 8,
            };
            let below = MonitorFromPoint(probe, MONITOR_DEFAULTTONULL);
            if below.is_invalid() {
                height_dip + 12.0
            } else {
                ((mi.rcMonitor.bottom - mi.rcWork.bottom).max(0) as f32 / scale + 12.0)
                    .clamp(24.0, height_dip + 12.0)
            }
        }
    }

    pub fn set_cloaked(hwnd: HWND, cloaked: bool) {
        unsafe {
            let val: i32 = if cloaked { 1 } else { 0 };
            let _ = DwmSetWindowAttribute(
                hwnd,
                DWMWA_CLOAK,
                &val as *const _ as *const _,
                size_of::<i32>() as u32,
            );
        }
    }

    pub fn place_behind_taskbar(hwnd: HWND) {
        let z_after = taskbar_z_after(hwnd);
        unsafe {
            let _ = SetWindowPos(
                hwnd,
                z_after,
                0,
                0,
                0,
                0,
                SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE,
            );
        }
    }

    pub fn move_anchored_offset_hwnd(
        hwnd: HWND,
        width_dip: f32,
        height_dip: f32,
        offset_y_dip: f32,
    ) {
        if let Some((x, y, _w, _h, _dpi)) =
            Self::compute_window_anchor_rect_offset(hwnd, width_dip, height_dip, offset_y_dip)
        {
            let z_after = taskbar_z_after(hwnd);
            unsafe {
                let _ = SetWindowPos(hwnd, z_after, x, y, 0, 0, SWP_NOSIZE | SWP_NOACTIVATE);
            }
        }
    }

    pub fn move_anchored_offset_fast_hwnd(
        hwnd: HWND,
        width_dip: f32,
        height_dip: f32,
        offset_y_dip: f32,
    ) {
        if let Some((x, y, _w, _h, _dpi)) =
            Self::compute_window_anchor_rect_offset(hwnd, width_dip, height_dip, offset_y_dip)
        {
            unsafe {
                let _ = SetWindowPos(
                    hwnd,
                    HWND::default(),
                    x,
                    y,
                    0,
                    0,
                    SWP_NOSIZE | SWP_NOACTIVATE | SWP_NOZORDER,
                );
            }
        }
    }

    pub fn resize_and_anchor_hwnd(
        hwnd: HWND,
        width_dip: f32,
        height_dip: f32,
    ) -> Option<(u32, u32, u32)> {
        let anchor = Self::compute_window_anchor_rect_offset(hwnd, width_dip, height_dip, 0.0);
        if let Some((x, y, w, h, _dpi)) = anchor {
            unsafe {
                let _ = SetWindowPos(
                    hwnd,
                    HWND::default(),
                    x,
                    y,
                    w,
                    h,
                    SWP_NOACTIVATE | SWP_NOZORDER,
                );
            }
        }
        anchor.map(|(_, _, w, h, dpi)| (w as u32, h as u32, dpi))
    }

    pub fn show_cloaked_at_rest(
        hwnd: HWND,
        width_dip: f32,
        height_dip: f32,
        dark_mode: bool,
    ) -> Option<(u32, u32, u32)> {
        Self::set_cloaked(hwnd, true);
        let anchor = Self::compute_anchor_rect_offset(hwnd, width_dip, height_dip, 0.0);
        unsafe {
            if let Some((x, y, w, h, _dpi)) = anchor {
                let _ = SetWindowPos(
                    hwnd,
                    HWND_TOPMOST,
                    x,
                    y,
                    w,
                    (h - 1).max(1),
                    SWP_NOACTIVATE,
                );
            }
            let _ = ShowWindow(hwnd, SW_SHOW);
            let _ = SetForegroundWindow(hwnd);
            // Re-apply DWM backdrop and trigger a real size change while cloaked so Win11 Acrylic binds before first frame is shown.
            let _ = apply_dwm_style(hwnd, dark_mode);
            let z_after = taskbar_z_after(hwnd);
            if let Some((x, y, w, h, _dpi)) = anchor {
                let _ = SetWindowPos(
                    hwnd,
                    z_after,
                    x,
                    y,
                    w,
                    h,
                    SWP_NOACTIVATE | SWP_FRAMECHANGED,
                );
            }
        }
        anchor.map(|(_, _, w, h, dpi)| (w as u32, h as u32, dpi))
    }

    pub fn reveal_after_paint(
        hwnd: HWND,
        width_dip: f32,
        height_dip: f32,
        start_offset_y_dip: f32,
    ) {
        unsafe {
            let _ = ValidateRect(hwnd, None);
            let _ = DwmFlush();
        }
        if start_offset_y_dip > 0.0 {
            Self::move_anchored_offset_hwnd(hwnd, width_dip, height_dip, start_offset_y_dip);
            unsafe {
                let _ = DwmFlush();
            }
        }
        Self::set_cloaked(hwnd, false);
        unsafe {
            let _ = BringWindowToTop(hwnd);
            let _ = SetForegroundWindow(hwnd);
            let _ = SetActiveWindow(hwnd);
        }
    }

    pub fn hide_hwnd(hwnd: HWND) {
        unsafe {
            let _ = ShowWindow(hwnd, SW_HIDE);
        }
    }

    pub fn is_hwnd_visible(hwnd: HWND) -> bool {
        unsafe { IsWindowVisible(hwnd).as_bool() }
    }

    pub fn release_render_target(&mut self) {
        self.render_target = None;
        self.anim = None;
        self.current_offset_y_dip = 0.0;
        self.hover = None;
        self.pressed = None;
        self.settings.clear_transient();
    }

    pub fn apply_theme(&mut self, dark_mode: bool) {
        self.has_backdrop = apply_dwm_style(self.hwnd, dark_mode);
    }

    pub fn sync_render_target_size(&mut self, width_px: u32, height_px: u32, dpi: u32) {
        let next_dpi = dpi.max(96);
        let dpi_changed = self.dpi != next_dpi;
        self.dpi = next_dpi;
        if let Some(rt) = &self.render_target {
            let target_w = width_px.max(1);
            let target_h = height_px.max(1);
            unsafe {
                let cur = rt.GetPixelSize();
                if cur.width != target_w || cur.height != target_h {
                    let _ = rt.Resize(&D2D_SIZE_U {
                        width: target_w,
                        height: target_h,
                    });
                }
                if dpi_changed {
                    rt.SetDpi(self.dpi as f32, self.dpi as f32);
                }
            }
        }
    }

    pub fn ensure_render_target(
        &mut self,
        ctx: &RenderContext,
    ) -> Result<ID2D1HwndRenderTarget, String> {
        if let Some(rt) = &self.render_target {
            return Ok(rt.clone());
        }
        let mut rc = RECT::default();
        unsafe {
            let _ = GetClientRect(self.hwnd, &mut rc);
        }
        let w = (rc.right - rc.left).max(1) as u32;
        let h = (rc.bottom - rc.top).max(1) as u32;
        let dpi = unsafe { GetDpiForWindow(self.hwnd).max(96) };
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
            hwnd: self.hwnd,
            pixelSize: D2D_SIZE_U {
                width: w,
                height: h,
            },
            presentOptions: D2D1_PRESENT_OPTIONS_IMMEDIATELY,
        };
        let rt = unsafe {
            ctx.d2d_factory
                .CreateHwndRenderTarget(&rt_props, &hwnd_props)
                .map_err(|e| format!("CreateHwndRenderTarget failed: {e}"))?
        };
        self.render_target = Some(rt.clone());
        Ok(rt)
    }

    pub fn paint(&mut self, ctx: &RenderContext, state: &PaintState<'_>) {
        let Ok(rt) = self.ensure_render_target(ctx) else {
            return;
        };
        if let Err(err) = paint_flyout(ctx, &rt, state) {
            if err.code().0 == D2DERR_RECREATE_TARGET {
                self.render_target = None;
            }
        }
    }

    pub fn paint_embedded_settings(
        &mut self,
        ctx: &RenderContext,
        state: &SettingsPaintState<'_>,
    ) {
        let Ok(rt) = self.ensure_render_target(ctx) else {
            return;
        };
        if let Err(err) = paint_settings(ctx, &rt, state) {
            if err.code().0 == D2DERR_RECREATE_TARGET {
                self.render_target = None;
            }
        }
    }
}

fn taskbar_z_after(hwnd: HWND) -> HWND {
    unsafe {
        let monitor = MonitorFromWindow(hwnd, MONITOR_DEFAULTTONEAREST);
        let mut mi = MONITORINFO {
            cbSize: size_of::<MONITORINFO>() as u32,
            ..Default::default()
        };
        let is_primary = if GetMonitorInfoW(monitor, &mut mi).as_bool() {
            (mi.dwFlags & MONITORINFOF_PRIMARY) != 0
        } else {
            true
        };
        let class_name = if is_primary {
            w!("Shell_TrayWnd")
        } else {
            w!("Shell_SecondaryTrayWnd")
        };
        if let Ok(tb) = FindWindowW(class_name, None) {
            if !tb.0.is_null() {
                return tb;
            }
        }
        HWND_TOPMOST
    }
}

fn apply_dwm_style(hwnd: HWND, dark_mode: bool) -> bool {
    unsafe {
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

        let backdrop = DWMSBT_TRANSIENTWINDOW;
        let backdrop_ok = DwmSetWindowAttribute(
            hwnd,
            DWMWA_SYSTEMBACKDROP_TYPE,
            &backdrop as *const _ as *const _,
            size_of::<i32>() as u32,
        )
        .is_ok();

        let disable_transitions: i32 = 1;
        let _ = DwmSetWindowAttribute(
            hwnd,
            DWMWA_TRANSITIONS_FORCEDISABLED,
            &disable_transitions as *const _ as *const _,
            size_of::<i32>() as u32,
        );

        let margins = MARGINS {
            cxLeftWidth: -1,
            cxRightWidth: -1,
            cyTopHeight: -1,
            cyBottomHeight: -1,
        };
        let _ = DwmExtendFrameIntoClientArea(hwnd, &margins);

        backdrop_ok
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::AppConfig;
    use crate::memory::MemoryStats;
    use windows::Win32::Foundation::{LPARAM, LRESULT, WPARAM};
    use windows::Win32::System::Com::{CoInitializeEx, COINIT_APARTMENTTHREADED};
    use windows::Win32::System::LibraryLoader::GetModuleHandleW;
    use windows::Win32::UI::WindowsAndMessaging::{DefWindowProcW, DestroyWindow};

    unsafe extern "system" fn test_wnd_proc(
        hwnd: HWND,
        msg: u32,
        wparam: WPARAM,
        lparam: LPARAM,
    ) -> LRESULT {
        DefWindowProcW(hwnd, msg, wparam, lparam)
    }

    #[test]
    fn flyout_create_show_paint_overview_and_embedded_settings_does_not_crash() {
        use crate::render::settings_paint::{NumericField, OpenDropdown, SettingsHit, SettingsTab};

        unsafe {
            let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
            let hinstance: HINSTANCE = GetModuleHandleW(None)
                .expect("GetModuleHandleW")
                .into();
            let _ = FlyoutWindow::register_class(hinstance, Some(test_wnd_proc));
            let ctx = RenderContext::new().expect("RenderContext::new");
            let mut flyout = FlyoutWindow::create(hinstance, true).expect("FlyoutWindow::create");

            let (ow, oh) = FlyoutView::Overview.dimensions_dip();
            if let Some((w, h, dpi)) = FlyoutWindow::show_cloaked_at_rest(flyout.hwnd, ow, oh, true)
            {
                flyout.sync_render_target_size(w, h, dpi);
            }

            let stats = MemoryStats::query().expect("MemoryStats::query");
            let config = AppConfig::default();

            for dark in [true, false] {
                for is_cleaning in [false, true] {
                    let state = PaintState {
                        stats: &stats,
                        config: &config,
                        dark_mode: dark,
                        has_backdrop: flyout.has_backdrop,
                        is_elevated: false,
                        is_cleaning,
                        last_clean: None,
                        hover: None,
                        pressed: None,
                    };
                    flyout.paint(&ctx, &state);
                }
            }
            FlyoutWindow::reveal_after_paint(flyout.hwnd, ow, oh, 0.0);

            let (sw, sh) = FlyoutView::Settings.dimensions_dip();
            if let Some((w, h, dpi)) = FlyoutWindow::resize_and_anchor_hwnd(flyout.hwnd, sw, sh) {
                flyout.sync_render_target_size(w, h, dpi);
            }
            for dark in [true, false] {
                for tab in [SettingsTab::General, SettingsTab::Cleaning, SettingsTab::Tray] {
                    let overlays: Vec<Option<OpenDropdown>> = match tab {
                        SettingsTab::General => vec![None, Some(OpenDropdown::Language)],
                        SettingsTab::Tray => {
                            vec![None, Some(OpenDropdown::LeftClick), Some(OpenDropdown::MiddleClick)]
                        }
                        _ => vec![None],
                    };
                    for dd in overlays {
                        for (tab_anim, dd_progress) in [
                            (None, 1.0f32),
                            (Some((SettingsTab::General, 0.5)), 0.5f32),
                        ] {
                            let s_state = SettingsPaintState {
                                config: &config,
                                tab,
                                dark_mode: dark,
                                has_backdrop: flyout.has_backdrop,
                                hover: None,
                                focused: Some(SettingsHit::Tab(tab)),
                                open_dropdown: dd,
                                tab_anim: if tab != SettingsTab::General {
                                    tab_anim
                                } else {
                                    None
                                },
                                dropdown_anim: dd.map(|d| (d, dd_progress)),
                                editing_field: if tab == SettingsTab::Cleaning {
                                    Some(NumericField::AutoThreshold)
                                } else if tab == SettingsTab::Tray {
                                    Some(NumericField::WarnThreshold)
                                } else {
                                    None
                                },
                                edit_buffer: "85",
                                edit_select_all: true,
                            };
                            flyout.paint_embedded_settings(&ctx, &s_state);
                        }
                    }
                }
            }

            FlyoutWindow::hide_hwnd(flyout.hwnd);
            flyout.release_render_target();
            assert!(!FlyoutWindow::is_hwnd_visible(flyout.hwnd));
            assert!(flyout.render_target.is_none());
            let _ = DestroyWindow(flyout.hwnd);
        }
    }
}
