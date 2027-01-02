use crate::config::{
    AppConfig, TrayClickAction, COLOR_TEXT_AUTO, MENU_INTERVAL_PRESETS, MENU_THRESHOLD_PRESETS,
};
use crate::i18n::{strings_for, Strings};
use crate::memory::cleaner::{clean_memory, is_elevated, relaunch_elevated, CleanResult};
use crate::memory::MemoryStats;
use crate::render::flyout_paint::{hit_test, FlyoutPaintTarget, PaintState, FLYOUT_WIDTH_DIP};
use crate::render::settings_paint::{
    focusable_targets, settings_hit_test, NumericField, OpenDropdown, SettingsHit,
    SettingsPaintState, SettingsTab, SETTINGS_HEIGHT_DIP,
};
use crate::render::tray_icon::{render_tray_icon, OwnedIcon};
use crate::render::{query_is_dark_apps, query_is_dark_taskbar, RenderContext};
use crate::ui::confirm::{show_confirm_dialog, ConfirmDialogOptions, ConfirmKind};
use crate::ui::flyout::{FlyoutAnim, FlyoutView, FlyoutWindow};
use crate::ui::settings::{pick_color_dialog, pick_font_dialog};
use std::cell::RefCell;
use std::mem::size_of;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Mutex;
use std::time::{Duration, Instant};
use windows::core::{w, PCSTR, PCWSTR};
use windows::Win32::Foundation::{
    CloseHandle, GetLastError, ERROR_ALREADY_EXISTS, HANDLE, HWND, LPARAM, LRESULT, POINT, RECT,
    WPARAM,
};
use windows::Win32::Graphics::Dwm::DwmFlush;
use windows::Win32::Graphics::Gdi::{
    BeginPaint, EndPaint, GetMonitorInfoW, InvalidateRect, MonitorFromPoint, MONITORINFO,
    MONITOR_DEFAULTTONEAREST, PAINTSTRUCT,
};
use windows::Win32::System::Com::{CoInitializeEx, CoUninitialize, COINIT_APARTMENTTHREADED};
use windows::Win32::System::LibraryLoader::{GetModuleHandleW, GetProcAddress, LoadLibraryW};
use windows::Win32::System::ProcessStatus::EmptyWorkingSet;
use windows::Win32::System::Threading::{CreateMutexW, GetCurrentProcess};
use windows::Win32::UI::HiDpi::GetDpiForWindow;
use windows::Win32::UI::Input::KeyboardAndMouse::{
    GetKeyState, VK_BACK, VK_CONTROL, VK_DELETE, VK_DOWN, VK_ESCAPE, VK_LEFT, VK_RETURN, VK_RIGHT,
    VK_SHIFT, VK_SPACE, VK_TAB, VK_UP,
};
use windows::Win32::UI::Shell::{
    Shell_NotifyIconW, NIF_ICON, NIF_MESSAGE, NIF_TIP, NIM_ADD, NIM_DELETE, NIM_MODIFY,
    NOTIFYICONDATAW,
};
use windows::Win32::UI::WindowsAndMessaging::{
    AppendMenuW, CreatePopupMenu, CreateWindowExW, DefWindowProcW, DestroyMenu, DispatchMessageW,
    GetCursorPos, GetMessageW, KillTimer, LoadCursorW, LoadIconW, PostMessageW, PostQuitMessage,
    RegisterClassW, RegisterWindowMessageW, SetCursor, SetForegroundWindow, SetTimer, SetWindowPos,
    TrackPopupMenuEx, TranslateMessage, HTCLIENT, HWND_TOPMOST, IDC_ARROW, IDC_HAND, IDC_IBEAM,
    MF_CHECKED, MF_POPUP, MF_SEPARATOR, MF_STRING, MF_UNCHECKED, MSG, SWP_NOACTIVATE, SWP_NOMOVE,
    SWP_NOSIZE, TPM_BOTTOMALIGN, TPM_LEFTALIGN, TPM_RETURNCMD, TPM_RIGHTBUTTON, TPM_TOPALIGN,
    TPM_WORKAREA, WA_INACTIVE, WM_ACTIVATE, WM_APP, WM_CHAR, WM_DESTROY, WM_DPICHANGED,
    WM_ERASEBKGND, WM_KEYDOWN, WM_LBUTTONDOWN, WM_LBUTTONUP, WM_MBUTTONUP, WM_MOUSEMOVE, WM_NULL,
    WM_PAINT, WM_RBUTTONUP, WM_SETCURSOR, WM_SETTINGCHANGE, WM_SIZE, WM_TIMER, WNDCLASSW,
    WS_EX_TOOLWINDOW, WS_EX_TOPMOST,
};

const TRAY_CLASS_NAME: PCWSTR = w!("MemPure_TrayHost");
const WM_TRAY_ICON: u32 = WM_APP + 1;
const TRAY_ICON_ID: u32 = 1;
const TIMER_REFRESH_ID: usize = 1;
const TIMER_REFRESH_MS: u32 = 1000;
const TIMER_OPEN_ON_START_ID: usize = 3;
const WM_ANIM_TICK: u32 = WM_APP + 2;
const WM_CLEAN_DONE: u32 = WM_APP + 3;
const ANIM_DURATION_MS: u64 = 200;
const SLIDE_IN_DURATION_MS: u64 = 240;
const SLIDE_OUT_DURATION_MS: u64 = 180;
const AUTO_CLEAN_COOLDOWN: Duration = Duration::from_secs(60);
const DEACTIVATE_HIDE_SUPPRESS_MS: u64 = 300;

// Menu command IDs
const CMD_CLEAN: usize = 1001;
const CMD_SETTINGS: usize = 1002;
const CMD_ELEVATE: usize = 1003;
const CMD_EXIT: usize = 1004;

const CMD_AREA_WORKING_SETS: usize = 1101;
const CMD_AREA_SYSTEM_CACHE: usize = 1102;
const CMD_AREA_MODIFIED_PAGE: usize = 1103;
const CMD_AREA_STANDBY: usize = 1104;
const CMD_AREA_STANDBY_LOW: usize = 1105;
const CMD_AREA_MODIFIED_FILE: usize = 1106;
const CMD_AREA_REGISTRY_CACHE: usize = 1107;
const CMD_AREA_COMBINE_LISTS: usize = 1108;

const CMD_THRESH_OFF: usize = 1200;
const CMD_THRESH_BASE: usize = 1201;
const CMD_INTERVAL_OFF: usize = 1300;
const CMD_INTERVAL_BASE: usize = 1301;

#[derive(Clone, PartialEq, Eq)]
struct TrayRenderKey {
    percent: u8,
    dpi: u32,
    dark_taskbar: bool,
    warning_pct: u8,
    danger_pct: u8,
    font: String,
    font_size: u8,
    font_weight: u16,
    color_text: u32,
    color_warning: u32,
    color_danger: u32,
}

impl TrayRenderKey {
    fn from(cfg: &AppConfig, percent: u8, dpi: u32, dark_taskbar: bool) -> Self {
        Self {
            percent,
            dpi,
            dark_taskbar,
            warning_pct: cfg.warning_percent,
            danger_pct: cfg.danger_percent,
            font: cfg.tray_font.clone(),
            font_size: cfg.tray_font_size,
            font_weight: cfg.tray_font_weight,
            color_text: cfg.color_text,
            color_warning: cfg.color_warning,
            color_danger: cfg.color_danger,
        }
    }
}

enum ColorSlot {
    Text,
    Warning,
    Danger,
}

enum AggressiveArea {
    StandbyList,
    ModifiedPageList,
}

struct CleanCompletion {
    result: CleanResult,
    is_auto: bool,
}

static CLEAN_RESULT_SLOT: Mutex<Option<CleanCompletion>> = Mutex::new(None);

enum PendingAction {
    ToggleFlyout,
    OpenSettings,
    BackToOverview,
    CleanNow { manual: bool, from_tray: bool },
    RelaunchElevated { args: &'static str },
    ConfirmEnableAggressiveArea(AggressiveArea),
    ShowContextMenu,
    PickFont,
    PickColor(ColorSlot),
    Exit,
}

struct AppState {
    host_hwnd: HWND,
    flyout: FlyoutWindow,
    render_ctx: RenderContext,
    config: AppConfig,
    stats: MemoryStats,
    last_clean: Option<CleanResult>,
    clean_in_progress: bool,
    pending_clean_after_slide_out: Option<bool>,
    last_auto_clean: Instant,
    last_interval_clean: Instant,
    last_deactivate_hide: Option<Instant>,
    modal_dialog_open: bool,
    tray_icon: Option<OwnedIcon>,
    tray_key: Option<TrayRenderKey>,
    taskbar_created_msg: u32,
    dark_taskbar: bool,
    dark_apps: bool,
    is_elevated: bool,
}

impl AppState {
    fn refresh_stats(&mut self) {
        if let Ok(stats) = MemoryStats::query() {
            self.stats = stats;
        }
    }

    fn current_tray_dpi(&self) -> u32 {
        unsafe { GetDpiForWindow(self.host_hwnd).max(96) }
    }

    fn visible_flyout_hwnd(&self) -> Option<HWND> {
        if FlyoutWindow::is_hwnd_visible(self.flyout.hwnd)
            && !matches!(self.flyout.anim, Some(FlyoutAnim::SlideOut { .. }))
        {
            Some(self.flyout.hwnd)
        } else {
            None
        }
    }

    fn format_tooltip(&self) -> String {
        let s = strings_for(self.config.language);
        format!(
            "{}: {:.1}%\n{}: {:.1}%\n{}: {:.1}%",
            s.tip_physical,
            self.stats.load_percent_f,
            s.tip_virtual,
            self.stats.commit_percent_f,
            s.tip_system_ws,
            self.stats.system_ws_percent_f,
        )
    }

    fn update_tray(&mut self, force_redraw: bool) {
        let dpi = self.current_tray_dpi();
        let key = TrayRenderKey::from(&self.config, self.stats.load_percent, dpi, self.dark_taskbar);

        let icon_changed =
            force_redraw || self.tray_key.as_ref() != Some(&key) || self.tray_icon.is_none();
        let tip = self.format_tooltip();

        if icon_changed {
            if let Ok(new_icon) = render_tray_icon(
                &self.render_ctx,
                key.percent,
                key.dpi,
                &self.config,
                key.dark_taskbar,
            ) {
                let nid = make_nid(self.host_hwnd, new_icon.0, &tip);
                unsafe {
                    if force_redraw || self.tray_icon.is_none() {
                        if !Shell_NotifyIconW(NIM_ADD, &nid).as_bool() {
                            let _ = Shell_NotifyIconW(NIM_MODIFY, &nid);
                        }
                    } else if !Shell_NotifyIconW(NIM_MODIFY, &nid).as_bool() {
                        let _ = Shell_NotifyIconW(NIM_ADD, &nid);
                    }
                }
                self.tray_icon = Some(new_icon);
                self.tray_key = Some(key);
            }
        } else if let Some(icon) = &self.tray_icon {
            let nid = NOTIFYICONDATAW {
                cbSize: size_of::<NOTIFYICONDATAW>() as u32,
                hWnd: self.host_hwnd,
                uID: TRAY_ICON_ID,
                uFlags: NIF_TIP,
                hIcon: icon.0,
                szTip: encode_wbuf::<128>(&tip),
                ..Default::default()
            };
            unsafe {
                let _ = Shell_NotifyIconW(NIM_MODIFY, &nid);
            }
        }
    }

    fn start_clean_async(&mut self, is_auto: bool) -> (Option<HWND>, Option<PendingAction>) {
        if self.clean_in_progress {
            return (None, None);
        }
        let mask = if is_auto {
            self.config.effective_auto_clean_mask()
        } else {
            self.config.clean_mask.clone()
        };
        if !mask.any_enabled() {
            self.last_clean = Some(CleanResult {
                before_used: self.stats.used_phys,
                after_used: self.stats.used_phys,
                ..Default::default()
            });
            return (self.visible_flyout_hwnd(), None);
        }
        if !self.is_elevated {
            self.last_clean = Some(CleanResult {
                before_used: self.stats.used_phys,
                after_used: self.stats.used_phys,
                requires_admin: true,
                ..Default::default()
            });
            return (
                self.visible_flyout_hwnd(),
                if is_auto {
                    None
                } else {
                    Some(PendingAction::RelaunchElevated {
                        args: "--clean-and-open",
                    })
                },
            );
        }

        self.clean_in_progress = true;
        let host_hwnd_raw = self.host_hwnd.0 as usize;
        let spawned = std::thread::Builder::new()
            .name("mempure-clean".to_string())
            .spawn(move || {
                let result = clean_memory(&mask);
                {
                    let mut slot = CLEAN_RESULT_SLOT
                        .lock()
                        .unwrap_or_else(|e| e.into_inner());
                    *slot = Some(CleanCompletion { result, is_auto });
                }
                unsafe {
                    let _ = PostMessageW(
                        HWND(host_hwnd_raw as *mut _),
                        WM_CLEAN_DONE,
                        WPARAM(0),
                        LPARAM(0),
                    );
                }
            });
        if spawned.is_err() {
            self.clean_in_progress = false;
        }
        (self.visible_flyout_hwnd(), None)
    }

    fn finish_clean(
        &mut self,
        completion: CleanCompletion,
    ) -> (Option<HWND>, Option<PendingAction>, bool) {
        self.clean_in_progress = false;
        if completion.result.requires_admin {
            self.last_clean = Some(completion.result);
            return (
                self.visible_flyout_hwnd(),
                if completion.is_auto {
                    None
                } else {
                    Some(PendingAction::RelaunchElevated {
                        args: "--clean-and-open",
                    })
                },
                false,
            );
        }
        self.last_clean = Some(completion.result);
        self.last_auto_clean = Instant::now();
        self.last_interval_clean = Instant::now();
        self.refresh_stats();
        self.update_tray(false);
        let vis = self.visible_flyout_hwnd();
        let should_trim = vis.is_none() && !FlyoutWindow::is_hwnd_visible(self.flyout.hwnd);
        (vis, None, should_trim)
    }

    fn maybe_auto_clean(&mut self) -> Option<HWND> {
        if !self.is_elevated || self.clean_in_progress || self.flyout.anim.is_some() {
            return None;
        }
        let eff = self.config.effective_auto_clean_mask();
        if !eff.any_enabled() {
            return None;
        }
        let now = Instant::now();
        let threshold_hit = self.config.auto_clean_enabled
            && self.stats.load_percent >= self.config.auto_clean_percent
            && now.duration_since(self.last_auto_clean) >= AUTO_CLEAN_COOLDOWN;
        let interval_hit = self.config.auto_clean_interval_enabled
            && now.duration_since(self.last_interval_clean)
                >= Duration::from_secs(self.config.auto_clean_interval_min as u64 * 60);

        if threshold_hit || interval_hit {
            let (hwnd_opt, _) = self.start_clean_async(true);
            return hwnd_opt;
        }
        None
    }

    fn commit_numeric_edit(&mut self) -> bool {
        let Some(field) = self.flyout.settings.editing_field.take() else {
            return false;
        };
        let buf = self.flyout.settings.edit_buffer.trim().to_string();
        self.flyout.settings.edit_buffer.clear();
        self.flyout.settings.edit_select_all = false;

        let Ok(val) = buf.parse::<u32>() else {
            return true;
        };

        let mut update_tray = false;
        match field {
            NumericField::AutoThreshold => {
                self.config.auto_clean_percent = val.clamp(10, 99) as u8;
            }
            NumericField::AutoInterval => {
                self.config.auto_clean_interval_min = val.clamp(1, 1440);
                self.last_interval_clean = Instant::now();
            }
            NumericField::WarnThreshold => {
                self.config.warning_percent = val.clamp(10, 95) as u8;
                self.config.sanitize();
                update_tray = true;
            }
            NumericField::DangerThreshold => {
                self.config.danger_percent = val.clamp(self.config.warning_percent as u32, 99) as u8;
                self.config.sanitize();
                update_tray = true;
            }
        }
        let _ = self.config.save();
        if update_tray {
            self.update_tray(false);
        }
        true
    }

    fn current_field_value(&self, field: NumericField) -> String {
        match field {
            NumericField::AutoThreshold => self.config.auto_clean_percent.to_string(),
            NumericField::AutoInterval => self.config.auto_clean_interval_min.to_string(),
            NumericField::WarnThreshold => self.config.warning_percent.to_string(),
            NumericField::DangerThreshold => self.config.danger_percent.to_string(),
        }
    }

    fn handle_flyout_click(
        &mut self,
        target: FlyoutPaintTarget,
    ) -> (Option<HWND>, Option<PendingAction>) {
        match target {
            FlyoutPaintTarget::OpenSettings => (None, Some(PendingAction::OpenSettings)),
            FlyoutPaintTarget::CleanButton => {
                if self.clean_in_progress {
                    (None, None)
                } else {
                    (
                        None,
                        Some(PendingAction::CleanNow {
                            manual: true,
                            from_tray: false,
                        }),
                    )
                }
            }
        }
    }

    fn handle_settings_click(
        &mut self,
        target: SettingsHit,
    ) -> (Option<HWND>, Option<PendingAction>) {
        // Commit any active numeric edit when interacting with a different control.
        if !matches!(target, SettingsHit::EditField(_)) {
            let _ = self.commit_numeric_edit();
        }

        // Close open dropdown when interacting with non-dropdown targets.
        if !matches!(
            target,
            SettingsHit::Tab(_)
                | SettingsHit::ToggleDropdown(_)
                | SettingsHit::SelectLanguage(_)
                | SettingsHit::SelectLeftClick(_)
                | SettingsHit::SelectMiddleClick(_)
        ) {
            let _ = self.flyout.settings.set_open_dropdown(None);
        }

        let mut action = None;
        let mut save = true;
        let mut update_tray = false;

        match target {
            SettingsHit::BackToOverview => {
                return (None, Some(PendingAction::BackToOverview));
            }
            SettingsHit::Tab(tab) => {
                let _ = self.flyout.settings.switch_tab(tab);
                save = false;
            }
            SettingsHit::ResetAll => {
                self.config = AppConfig::default();
                let _ = self.config.sync_skip_uac_task(self.is_elevated);
                let _ = self.config.sync_autostart(self.is_elevated);
                update_tray = true;
            }
            // General
            SettingsHit::ToggleAutostart => {
                self.config.start_with_windows = !self.config.start_with_windows;
                let _ = self.config.sync_autostart(self.is_elevated);
            }
            SettingsHit::ToggleStartMinimized => {
                self.config.start_minimized = !self.config.start_minimized;
            }
            SettingsHit::ToggleConfirmClean => {
                self.config.confirm_before_clean = !self.config.confirm_before_clean;
            }
            SettingsHit::ToggleSkipUac => {
                if !self.is_elevated {
                    save = false;
                    let args = if self.config.skip_uac {
                        "--open-settings --disable-skip-uac"
                    } else {
                        "--open-settings --enable-skip-uac"
                    };
                    action = Some(PendingAction::RelaunchElevated { args });
                } else {
                    self.config.skip_uac = !self.config.skip_uac;
                    let _ = self.config.sync_skip_uac_task(true);
                    let _ = self.config.sync_autostart(true);
                }
            }
            SettingsHit::ToggleDropdown(dd) => {
                let next = if self.flyout.settings.open_dropdown == Some(dd) {
                    None
                } else {
                    Some(dd)
                };
                let _ = self.flyout.settings.set_open_dropdown(next);
                save = false;
            }
            SettingsHit::SelectLanguage(lang) => {
                self.config.language = lang;
                let _ = self.flyout.settings.set_open_dropdown(None);
                update_tray = true;
            }
            // Memory Cleaning
            SettingsHit::ToggleAreaWorkingSets => {
                self.config.clean_mask.working_sets = !self.config.clean_mask.working_sets;
            }
            SettingsHit::ToggleAreaSystemCache => {
                self.config.clean_mask.system_file_cache =
                    !self.config.clean_mask.system_file_cache;
            }
            SettingsHit::ToggleAreaModifiedPage => {
                if !self.config.clean_mask.modified_page_list {
                    save = false;
                    action = Some(PendingAction::ConfirmEnableAggressiveArea(
                        AggressiveArea::ModifiedPageList,
                    ));
                } else {
                    self.config.clean_mask.modified_page_list = false;
                }
            }
            SettingsHit::ToggleAreaStandby => {
                if !self.config.clean_mask.standby_list {
                    save = false;
                    action = Some(PendingAction::ConfirmEnableAggressiveArea(
                        AggressiveArea::StandbyList,
                    ));
                } else {
                    self.config.clean_mask.standby_list = false;
                }
            }
            SettingsHit::ToggleAreaStandbyLow => {
                self.config.clean_mask.standby_list_low = !self.config.clean_mask.standby_list_low;
            }
            SettingsHit::ToggleAreaModifiedFile => {
                self.config.clean_mask.modified_file_cache =
                    !self.config.clean_mask.modified_file_cache;
            }
            SettingsHit::ToggleAreaRegistryCache => {
                self.config.clean_mask.registry_cache = !self.config.clean_mask.registry_cache;
            }
            SettingsHit::ToggleAreaCombineLists => {
                self.config.clean_mask.combine_memory_lists =
                    !self.config.clean_mask.combine_memory_lists;
            }
            SettingsHit::ToggleAutoThreshold => {
                self.config.auto_clean_enabled = !self.config.auto_clean_enabled;
            }
            SettingsHit::DecAutoThreshold => {
                self.config.auto_clean_percent =
                    self.config.auto_clean_percent.saturating_sub(5).max(10);
            }
            SettingsHit::IncAutoThreshold => {
                self.config.auto_clean_percent = (self.config.auto_clean_percent + 5).min(99);
            }
            SettingsHit::ToggleAutoInterval => {
                self.config.auto_clean_interval_enabled = !self.config.auto_clean_interval_enabled;
                self.last_interval_clean = Instant::now();
            }
            SettingsHit::DecAutoInterval => {
                self.config.auto_clean_interval_min =
                    self.config.auto_clean_interval_min.saturating_sub(5).max(1);
            }
            SettingsHit::IncAutoInterval => {
                self.config.auto_clean_interval_min =
                    (self.config.auto_clean_interval_min + 5).min(1440);
            }
            SettingsHit::EditField(field) => {
                if self.flyout.settings.editing_field != Some(field) {
                    let _ = self.commit_numeric_edit();
                    self.flyout.settings.editing_field = Some(field);
                    self.flyout.settings.edit_buffer = self.current_field_value(field);
                    self.flyout.settings.edit_select_all = true;
                } else {
                    self.flyout.settings.edit_select_all = true;
                }
                save = false;
            }
            // Tray Icon
            SettingsHit::PickColorWarning => {
                save = false;
                action = Some(PendingAction::PickColor(ColorSlot::Warning));
            }
            SettingsHit::DecWarnThreshold => {
                self.config.warning_percent = self.config.warning_percent.saturating_sub(5).max(10);
                self.config.sanitize();
                update_tray = true;
            }
            SettingsHit::IncWarnThreshold => {
                self.config.warning_percent = (self.config.warning_percent + 5).min(95);
                self.config.sanitize();
                update_tray = true;
            }
            SettingsHit::PickColorDanger => {
                save = false;
                action = Some(PendingAction::PickColor(ColorSlot::Danger));
            }
            SettingsHit::DecDangerThreshold => {
                self.config.danger_percent = self
                    .config
                    .danger_percent
                    .saturating_sub(5)
                    .max(self.config.warning_percent);
                self.config.sanitize();
                update_tray = true;
            }
            SettingsHit::IncDangerThreshold => {
                self.config.danger_percent = (self.config.danger_percent + 5).min(99);
                self.config.sanitize();
                update_tray = true;
            }
            SettingsHit::PickColorText => {
                save = false;
                action = Some(PendingAction::PickColor(ColorSlot::Text));
            }
            SettingsHit::PickFont => {
                save = false;
                action = Some(PendingAction::PickFont);
            }
            SettingsHit::SelectLeftClick(act) => {
                self.config.tray_left_click = act;
                let _ = self.flyout.settings.set_open_dropdown(None);
            }
            SettingsHit::SelectMiddleClick(act) => {
                self.config.tray_middle_click = act;
                let _ = self.flyout.settings.set_open_dropdown(None);
            }
        }

        if save {
            let _ = self.config.save();
        }
        if update_tray {
            self.update_tray(false);
        }
        (self.visible_flyout_hwnd(), action)
    }

    fn paint_flyout(&mut self) {
        match self.flyout.view {
            FlyoutView::Overview => {
                let paint_state = PaintState {
                    stats: &self.stats,
                    config: &self.config,
                    dark_mode: self.dark_apps,
                    has_backdrop: self.flyout.has_backdrop,
                    is_elevated: self.is_elevated,
                    is_cleaning: self.clean_in_progress,
                    last_clean: self.last_clean.as_ref(),
                    hover: self.flyout.hover,
                    pressed: self.flyout.pressed,
                };
                self.flyout.paint(&self.render_ctx, &paint_state);
            }
            FlyoutView::Settings => {
                let edit_buf = self.flyout.settings.edit_buffer.clone();
                let tab_anim = self.flyout.settings.sample_tab_anim();
                let dropdown_anim = self.flyout.settings.sample_dropdown_anim();
                let paint_state = SettingsPaintState {
                    config: &self.config,
                    tab: self.flyout.settings.tab,
                    dark_mode: self.dark_apps,
                    has_backdrop: self.flyout.has_backdrop,
                    hover: self.flyout.settings.hover,
                    focused: if self.flyout.settings.focus_visible {
                        self.flyout.settings.focused
                    } else {
                        None
                    },
                    open_dropdown: self.flyout.settings.open_dropdown,
                    tab_anim,
                    dropdown_anim,
                    editing_field: self.flyout.settings.editing_field,
                    edit_buffer: &edit_buf,
                    edit_select_all: self.flyout.settings.edit_select_all,
                };
                self.flyout
                    .paint_embedded_settings(&self.render_ctx, &paint_state);
            }
        }
    }

    fn remove_tray_icon(&mut self) {
        let nid = NOTIFYICONDATAW {
            cbSize: size_of::<NOTIFYICONDATAW>() as u32,
            hWnd: self.host_hwnd,
            uID: TRAY_ICON_ID,
            ..Default::default()
        };
        unsafe {
            let _ = Shell_NotifyIconW(NIM_DELETE, &nid);
        }
        self.tray_icon = None;
    }
}

thread_local! {
    static APP_STATE: RefCell<Option<AppState>> = const { RefCell::new(None) };
}

fn enable_dark_mode_menus() {
    type SetPreferredAppModeFn = unsafe extern "system" fn(i32) -> i32;
    type FlushMenuThemesFn = unsafe extern "system" fn();

    unsafe {
        if let Ok(uxtheme) = LoadLibraryW(w!("uxtheme.dll")) {
            if let Some(proc_addr) = GetProcAddress(uxtheme, PCSTR(135usize as *const u8)) {
                let func: SetPreferredAppModeFn = std::mem::transmute(proc_addr);
                let _ = func(1);
            }
            if let Some(proc_addr) = GetProcAddress(uxtheme, PCSTR(136usize as *const u8)) {
                let func: FlushMenuThemesFn = std::mem::transmute(proc_addr);
                func();
            }
        }
    }
}

fn encode_wbuf<const N: usize>(text: &str) -> [u16; N] {
    let mut buf = [0u16; N];
    for (i, ch) in text.encode_utf16().take(N - 1).enumerate() {
        buf[i] = ch;
    }
    buf
}

fn make_nid(
    hwnd: HWND,
    hicon: windows::Win32::UI::WindowsAndMessaging::HICON,
    tip: &str,
) -> NOTIFYICONDATAW {
    NOTIFYICONDATAW {
        cbSize: size_of::<NOTIFYICONDATAW>() as u32,
        hWnd: hwnd,
        uID: TRAY_ICON_ID,
        uFlags: NIF_ICON | NIF_MESSAGE | NIF_TIP,
        uCallbackMessage: WM_TRAY_ICON,
        hIcon: hicon,
        szTip: encode_wbuf::<128>(tip),
        ..Default::default()
    }
}

fn trim_working_set() {
    unsafe {
        let _ = EmptyWorkingSet(GetCurrentProcess());
    }
}

fn invalidate_hwnd(hwnd: HWND) {
    unsafe {
        let _ = InvalidateRect(hwnd, None, false);
    }
}

fn invalidate_and_pace_if_needed(hwnd: HWND) {
    let needs_pace = APP_STATE.with(|cell| {
        cell.try_borrow()
            .ok()
            .and_then(|g| {
                g.as_ref().map(|s| {
                    s.flyout.view == FlyoutView::Settings && s.flyout.settings.has_active_anim()
                })
            })
            .unwrap_or(false)
    });
    if needs_pace {
        start_anim_pacer(hwnd);
    }
    invalidate_hwnd(hwnd);
}

fn wide_z(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

fn set_modal_guard(open: bool) {
    APP_STATE.with(|cell| {
        if let Ok(mut guard) = cell.try_borrow_mut() {
            if let Some(state) = guard.as_mut() {
                state.modal_dialog_open = open;
            }
        }
    });
}

fn restore_flyout_foreground(owner: Option<HWND>) {
    if let Some(h) = owner {
        if FlyoutWindow::is_hwnd_visible(h) {
            unsafe {
                let _ = SetForegroundWindow(h);
            }
        }
    }
}

static ANIM_ACTIVE: AtomicBool = AtomicBool::new(false);
static ANIM_THREAD_RUNNING: AtomicBool = AtomicBool::new(false);
static ANIM_TICK_PENDING: AtomicBool = AtomicBool::new(false);

fn stop_anim_pacer() {
    ANIM_ACTIVE.store(false, Ordering::Release);
    ANIM_TICK_PENDING.store(false, Ordering::Release);
}

fn start_anim_pacer(hwnd: HWND) {
    let hwnd_raw = hwnd.0 as usize;
    ANIM_ACTIVE.store(true, Ordering::Release);
    if ANIM_THREAD_RUNNING
        .compare_exchange(false, true, Ordering::AcqRel, Ordering::Acquire)
        .is_err()
    {
        return;
    }
    let spawned = std::thread::Builder::new()
        .name("mempure-vsync".to_string())
        .spawn(move || {
            let target = HWND(hwnd_raw as *mut _);
            loop {
                while ANIM_ACTIVE.load(Ordering::Acquire) {
                    let flushed = unsafe { DwmFlush().is_ok() };
                    if !flushed {
                        std::thread::sleep(Duration::from_millis(8));
                    }
                    if !ANIM_ACTIVE.load(Ordering::Acquire) {
                        break;
                    }
                    if !ANIM_TICK_PENDING.swap(true, Ordering::AcqRel) {
                        unsafe {
                            let _ = PostMessageW(target, WM_ANIM_TICK, WPARAM(0), LPARAM(0));
                        }
                    }
                }
                ANIM_THREAD_RUNNING.store(false, Ordering::Release);
                if ANIM_ACTIVE.load(Ordering::Acquire)
                    && ANIM_THREAD_RUNNING
                        .compare_exchange(false, true, Ordering::AcqRel, Ordering::Acquire)
                        .is_ok()
                {
                    continue;
                }
                break;
            }
        });
    if spawned.is_err() {
        ANIM_THREAD_RUNNING.store(false, Ordering::Release);
    }
}

fn reveal_flyout_with_paint(hwnd: HWND, view: FlyoutView, dark_apps: bool, animate_slide_in: bool) {
    let (w_dip, h_dip) = view.dimensions_dip();
    let dims = FlyoutWindow::show_cloaked_at_rest(hwnd, w_dip, h_dip, dark_apps);
    APP_STATE.with(|cell| {
        if let Ok(mut guard) = cell.try_borrow_mut() {
            if let Some(state) = guard.as_mut() {
                if let Some((w, h, dpi)) = dims {
                    state.flyout.sync_render_target_size(w, h, dpi);
                }
                state.paint_flyout();
            }
        }
    });
    let start_offset_y = if animate_slide_in {
        FlyoutWindow::compute_slide_distance_dip(hwnd, h_dip)
    } else {
        0.0
    };
    FlyoutWindow::reveal_after_paint(hwnd, w_dip, h_dip, start_offset_y);
    if animate_slide_in {
        APP_STATE.with(|cell| {
            if let Ok(mut guard) = cell.try_borrow_mut() {
                if let Some(state) = guard.as_mut() {
                    state.flyout.current_offset_y_dip = start_offset_y;
                    state.flyout.anim = Some(FlyoutAnim::SlideIn {
                        start_offset_y,
                        started_at: Instant::now(),
                        duration_ms: SLIDE_IN_DURATION_MS,
                    });
                }
            }
        });
        start_anim_pacer(hwnd);
    }
}

fn begin_flyout_slide_out(hwnd: HWND) {
    let prep = APP_STATE.with(|cell| {
        let Ok(mut guard) = cell.try_borrow_mut() else {
            return None;
        };
        let state = guard.as_mut()?;
        if !FlyoutWindow::is_hwnd_visible(hwnd) {
            return None;
        }
        if matches!(state.flyout.anim, Some(FlyoutAnim::SlideOut { .. })) {
            return None;
        }
        let _ = state.commit_numeric_edit();
        Some(state.flyout.current_height_dip)
    });
    let Some(height_dip) = prep else {
        return;
    };
    let target_offset = FlyoutWindow::compute_slide_distance_dip(hwnd, height_dip);
    let should_start = APP_STATE.with(|cell| {
        let Ok(mut guard) = cell.try_borrow_mut() else {
            return false;
        };
        let Some(state) = guard.as_mut() else {
            return false;
        };
        if !FlyoutWindow::is_hwnd_visible(hwnd) {
            return false;
        }
        if matches!(state.flyout.anim, Some(FlyoutAnim::SlideOut { .. })) {
            return false;
        }
        state.last_deactivate_hide = Some(Instant::now());
        state.flyout.anim = Some(FlyoutAnim::SlideOut {
            start_offset_y: state.flyout.current_offset_y_dip,
            target_offset_y: target_offset,
            started_at: Instant::now(),
            duration_ms: SLIDE_OUT_DURATION_MS,
        });
        true
    });
    if should_start {
        FlyoutWindow::place_behind_taskbar(hwnd);
        start_anim_pacer(hwnd);
    }
}

fn execute_action(action: PendingAction) {
    match action {
        PendingAction::ToggleFlyout => {
            enum TogglePlan {
                SlideOut(HWND),
                SlideInNew(HWND, bool),
            }
            let plan = APP_STATE.with(|cell| {
                let Ok(mut guard) = cell.try_borrow_mut() else {
                    return None;
                };
                let state = guard.as_mut()?;
                let flyout_hwnd = state.flyout.hwnd;
                let visible = FlyoutWindow::is_hwnd_visible(flyout_hwnd);
                if visible {
                    if matches!(state.flyout.anim, Some(FlyoutAnim::SlideOut { .. })) {
                        return None;
                    }
                    return Some(TogglePlan::SlideOut(flyout_hwnd));
                }
                let recently_hidden = state.last_deactivate_hide.is_some_and(|t| {
                    t.elapsed() < Duration::from_millis(DEACTIVATE_HIDE_SUPPRESS_MS)
                });
                if recently_hidden {
                    state.last_deactivate_hide = None;
                    return None;
                }
                state.flyout.view = FlyoutView::Overview;
                state.flyout.current_height_dip = FlyoutView::Overview.dimensions_dip().1;
                state.flyout.current_offset_y_dip = 0.0;
                state.flyout.anim = None;
                state.flyout.settings.clear_transient();
                state.refresh_stats();
                Some(TogglePlan::SlideInNew(flyout_hwnd, state.dark_apps))
            });

            match plan {
                Some(TogglePlan::SlideOut(hwnd)) => begin_flyout_slide_out(hwnd),
                Some(TogglePlan::SlideInNew(hwnd, dark_apps)) => {
                    reveal_flyout_with_paint(hwnd, FlyoutView::Overview, dark_apps, true);
                }
                None => {}
            }
        }
        PendingAction::OpenSettings => {
            enum OpenSettingsPlan {
                ResizeVisible(HWND),
                ReverseVisible(HWND, f32, Option<bool>),
                RevealHidden(HWND, bool),
            }
            let plan = APP_STATE.with(|cell| {
                let Ok(mut guard) = cell.try_borrow_mut() else {
                    return None;
                };
                let state = guard.as_mut()?;
                let hwnd = state.flyout.hwnd;
                let was_visible = FlyoutWindow::is_hwnd_visible(hwnd);
                let is_sliding_out =
                    matches!(state.flyout.anim, Some(FlyoutAnim::SlideOut { .. }));
                state.flyout.view = FlyoutView::Settings;
                state.flyout.hover = None;
                state.flyout.pressed = None;
                state.flyout.settings.clear_transient();
                if was_visible && !is_sliding_out {
                    state.flyout.anim = Some(FlyoutAnim::ResizeHeight {
                        start_h: state.flyout.current_height_dip,
                        target_h: SETTINGS_HEIGHT_DIP,
                        started_at: Instant::now(),
                        duration_ms: ANIM_DURATION_MS,
                    });
                    Some(OpenSettingsPlan::ResizeVisible(hwnd))
                } else if was_visible && is_sliding_out {
                    let start_off = state.flyout.current_offset_y_dip;
                    let pending_clean = state.pending_clean_after_slide_out.take();
                    state.flyout.current_height_dip = SETTINGS_HEIGHT_DIP;
                    state.flyout.anim = Some(FlyoutAnim::SlideIn {
                        start_offset_y: start_off,
                        started_at: Instant::now(),
                        duration_ms: SLIDE_IN_DURATION_MS,
                    });
                    Some(OpenSettingsPlan::ReverseVisible(
                        hwnd,
                        start_off,
                        pending_clean,
                    ))
                } else {
                    state.flyout.current_height_dip = SETTINGS_HEIGHT_DIP;
                    state.flyout.current_offset_y_dip = 0.0;
                    state.flyout.anim = None;
                    Some(OpenSettingsPlan::RevealHidden(hwnd, state.dark_apps))
                }
            });
            match plan {
                Some(OpenSettingsPlan::ResizeVisible(hwnd)) => {
                    start_anim_pacer(hwnd);
                    invalidate_hwnd(hwnd);
                }
                Some(OpenSettingsPlan::ReverseVisible(hwnd, start_off, pending_clean)) => {
                    let (w_dip, h_dip) = FlyoutView::Settings.dimensions_dip();
                    if let Some((w, h, dpi)) =
                        FlyoutWindow::resize_and_anchor_hwnd(hwnd, w_dip, h_dip)
                    {
                        APP_STATE.with(|cell| {
                            if let Ok(mut guard) = cell.try_borrow_mut() {
                                if let Some(state) = guard.as_mut() {
                                    state.flyout.sync_render_target_size(w, h, dpi);
                                }
                            }
                        });
                    }
                    FlyoutWindow::move_anchored_offset_hwnd(hwnd, w_dip, h_dip, start_off);
                    unsafe {
                        let _ = SetForegroundWindow(hwnd);
                    }
                    start_anim_pacer(hwnd);
                    invalidate_hwnd(hwnd);
                    if let Some(manual) = pending_clean {
                        execute_action(PendingAction::CleanNow {
                            manual,
                            from_tray: false,
                        });
                    }
                }
                Some(OpenSettingsPlan::RevealHidden(hwnd, dark_apps)) => {
                    reveal_flyout_with_paint(hwnd, FlyoutView::Settings, dark_apps, true);
                }
                None => {}
            }
        }
        PendingAction::BackToOverview => {
            let hwnd_opt = APP_STATE.with(|cell| {
                let Ok(mut guard) = cell.try_borrow_mut() else {
                    return None;
                };
                let state = guard.as_mut()?;
                let _ = state.commit_numeric_edit();
                state.flyout.settings.clear_transient();
                state.flyout.view = FlyoutView::Overview;
                state.flyout.hover = None;
                state.flyout.pressed = None;
                state.refresh_stats();
                let target_h = FlyoutView::Overview.dimensions_dip().1;
                state.flyout.anim = Some(FlyoutAnim::ResizeHeight {
                    start_h: state.flyout.current_height_dip,
                    target_h,
                    started_at: Instant::now(),
                    duration_ms: ANIM_DURATION_MS,
                });
                Some(state.flyout.hwnd)
            });
            if let Some(hwnd) = hwnd_opt {
                start_anim_pacer(hwnd);
                invalidate_hwnd(hwnd);
            }
        }
        PendingAction::CleanNow { manual, from_tray } => {
            let already_cleaning = APP_STATE.with(|cell| {
                cell.try_borrow()
                    .ok()
                    .and_then(|g| g.as_ref().map(|s| s.clean_in_progress))
                    .unwrap_or(false)
            });
            if already_cleaning {
                return;
            }

            if from_tray {
                let slide_out_hwnd = APP_STATE.with(|cell| {
                    let Ok(guard) = cell.try_borrow() else {
                        return None;
                    };
                    let state = guard.as_ref()?;
                    let h = state.flyout.hwnd;
                    if FlyoutWindow::is_hwnd_visible(h)
                        && !matches!(state.flyout.anim, Some(FlyoutAnim::SlideOut { .. }))
                    {
                        Some(h)
                    } else {
                        None
                    }
                });
                if let Some(h) = slide_out_hwnd {
                    begin_flyout_slide_out(h);
                }
            }

            let deferred = APP_STATE.with(|cell| {
                let Ok(mut guard) = cell.try_borrow_mut() else {
                    return false;
                };
                let Some(state) = guard.as_mut() else {
                    return false;
                };
                if FlyoutWindow::is_hwnd_visible(state.flyout.hwnd)
                    && matches!(state.flyout.anim, Some(FlyoutAnim::SlideOut { .. }))
                {
                    state.pending_clean_after_slide_out = Some(manual);
                    true
                } else {
                    false
                }
            });
            if deferred {
                return;
            }

            if manual {
                let confirm_info = APP_STATE.with(|cell| {
                    let Ok(guard) = cell.try_borrow() else {
                        return None;
                    };
                    let state = guard.as_ref()?;
                    if state.config.confirm_before_clean && state.is_elevated {
                        let s = strings_for(state.config.language);
                        Some((
                            state.render_ctx.clone(),
                            state.dark_apps,
                            state.visible_flyout_hwnd(),
                            state.config.language,
                            s.confirm_clean_title,
                            s.confirm_clean_body,
                            s.btn_confirm,
                            s.btn_cancel,
                        ))
                    } else {
                        None
                    }
                });
                if let Some((ctx, dark_mode, owner, language, title, body, yes_label, no_label)) =
                    confirm_info
                {
                    set_modal_guard(true);
                    let accepted = show_confirm_dialog(
                        &ctx,
                        &ConfirmDialogOptions {
                            owner,
                            language,
                            title,
                            body,
                            yes_label,
                            no_label,
                            kind: ConfirmKind::Question,
                            default_yes: true,
                            dark_mode,
                        },
                    );
                    set_modal_guard(false);
                    restore_flyout_foreground(owner);
                    if !accepted {
                        return;
                    }
                }
            }

            let result = APP_STATE.with(|cell| {
                let Ok(mut guard) = cell.try_borrow_mut() else {
                    return None;
                };
                guard.as_mut().map(|state| state.start_clean_async(!manual))
            });
            if let Some((inv_hwnd, follow_up)) = result {
                if let Some(hwnd) = inv_hwnd {
                    invalidate_hwnd(hwnd);
                }
                if let Some(next) = follow_up {
                    execute_action(next);
                }
            }
        }
        PendingAction::RelaunchElevated { args } => {
            if relaunch_elevated(args).is_ok() {
                unsafe {
                    PostQuitMessage(0);
                }
            }
        }
        PendingAction::ConfirmEnableAggressiveArea(area) => {
            let prompt = APP_STATE.with(|cell| {
                let Ok(guard) = cell.try_borrow() else {
                    return None;
                };
                let state = guard.as_ref()?;
                let s = strings_for(state.config.language);
                let body = match area {
                    AggressiveArea::StandbyList => s.warn_standby_body,
                    AggressiveArea::ModifiedPageList => s.warn_modified_body,
                };
                Some((
                    state.render_ctx.clone(),
                    state.dark_apps,
                    state.visible_flyout_hwnd(),
                    state.config.language,
                    s.warn_area_title,
                    body,
                    s.btn_confirm,
                    s.btn_cancel,
                ))
            });
            if let Some((ctx, dark_mode, owner, language, title, body, yes_label, no_label)) =
                prompt
            {
                set_modal_guard(true);
                let accepted = show_confirm_dialog(
                    &ctx,
                    &ConfirmDialogOptions {
                        owner,
                        language,
                        title,
                        body,
                        yes_label,
                        no_label,
                        kind: ConfirmKind::Warning,
                        default_yes: false,
                        dark_mode,
                    },
                );
                set_modal_guard(false);
                restore_flyout_foreground(owner);
                if accepted {
                    let to_inv = APP_STATE.with(|cell| {
                        let Ok(mut guard) = cell.try_borrow_mut() else {
                            return None;
                        };
                        let state = guard.as_mut()?;
                        match area {
                            AggressiveArea::StandbyList => {
                                state.config.clean_mask.standby_list = true;
                            }
                            AggressiveArea::ModifiedPageList => {
                                state.config.clean_mask.modified_page_list = true;
                            }
                        }
                        let _ = state.config.save();
                        state.visible_flyout_hwnd()
                    });
                    if let Some(h) = to_inv {
                        invalidate_hwnd(h);
                    }
                }
            }
        }
        PendingAction::ShowContextMenu => {
            let snap = APP_STATE.with(|cell| {
                let Ok(guard) = cell.try_borrow() else {
                    return None;
                };
                let state = guard.as_ref()?;
                Some((
                    state.host_hwnd,
                    state.is_elevated,
                    state.config.clone(),
                    strings_for(state.config.language),
                ))
            });
            if let Some((hwnd, elevated, cfg, s)) = snap {
                let cmd = show_context_menu(hwnd, elevated, &cfg, s);
                if cmd != 0 {
                    dispatch_menu_command(cmd);
                }
            }
        }
        PendingAction::PickFont => {
            let snap = APP_STATE.with(|cell| {
                let Ok(guard) = cell.try_borrow() else {
                    return None;
                };
                let state = guard.as_ref()?;
                Some((
                    state.flyout.hwnd,
                    state.config.tray_font.clone(),
                    state.config.tray_font_size,
                    state.config.tray_font_weight,
                ))
            });
            if let Some((owner, fam, size_px, weight)) = snap {
                set_modal_guard(true);
                let picked = pick_font_dialog(owner, &fam, size_px, weight);
                set_modal_guard(false);
                restore_flyout_foreground(Some(owner));
                if let Some((new_fam, new_size, new_weight)) = picked {
                    let to_inv = APP_STATE.with(|cell| {
                        let Ok(mut guard) = cell.try_borrow_mut() else {
                            return None;
                        };
                        let state = guard.as_mut()?;
                        state.config.tray_font = new_fam;
                        state.config.tray_font_size = new_size;
                        state.config.tray_font_weight = new_weight;
                        let _ = state.config.save();
                        state.update_tray(false);
                        state.visible_flyout_hwnd()
                    });
                    if let Some(h) = to_inv {
                        invalidate_hwnd(h);
                    }
                }
            }
        }
        PendingAction::PickColor(slot) => {
            let snap = APP_STATE.with(|cell| {
                let Ok(guard) = cell.try_borrow() else {
                    return None;
                };
                let state = guard.as_ref()?;
                let cur = match slot {
                    ColorSlot::Text => {
                        if state.config.color_text == COLOR_TEXT_AUTO {
                            if state.dark_taskbar {
                                0x00FF_FFFF
                            } else {
                                0x0018_181C
                            }
                        } else {
                            state.config.color_text
                        }
                    }
                    ColorSlot::Warning => state.config.color_warning,
                    ColorSlot::Danger => state.config.color_danger,
                };
                Some((state.flyout.hwnd, cur))
            });
            if let Some((owner, cur_rgb)) = snap {
                set_modal_guard(true);
                let picked = pick_color_dialog(owner, cur_rgb);
                set_modal_guard(false);
                restore_flyout_foreground(Some(owner));
                if let Some(new_rgb) = picked {
                    let to_inv = APP_STATE.with(|cell| {
                        let Ok(mut guard) = cell.try_borrow_mut() else {
                            return None;
                        };
                        let state = guard.as_mut()?;
                        match slot {
                            ColorSlot::Text => state.config.color_text = new_rgb,
                            ColorSlot::Warning => state.config.color_warning = new_rgb,
                            ColorSlot::Danger => state.config.color_danger = new_rgb,
                        }
                        let _ = state.config.save();
                        state.update_tray(false);
                        state.visible_flyout_hwnd()
                    });
                    if let Some(h) = to_inv {
                        invalidate_hwnd(h);
                    }
                }
            }
        }
        PendingAction::Exit => unsafe {
            PostQuitMessage(0);
        },
    }
}

fn dispatch_menu_command(cmd: usize) {
    let mut action = None;
    let mut inv_hwnd = None;
    match cmd {
        CMD_CLEAN => {
            action = Some(PendingAction::CleanNow {
                manual: true,
                from_tray: false,
            })
        }
        CMD_SETTINGS => action = Some(PendingAction::OpenSettings),
        CMD_ELEVATE => {
            action = Some(PendingAction::RelaunchElevated { args: "--open" });
        }
        CMD_EXIT => action = Some(PendingAction::Exit),
        CMD_AREA_WORKING_SETS..=CMD_AREA_COMBINE_LISTS => {
            APP_STATE.with(|cell| {
                if let Ok(mut guard) = cell.try_borrow_mut() {
                    if let Some(state) = guard.as_mut() {
                        let m = &mut state.config.clean_mask;
                        match cmd {
                            CMD_AREA_WORKING_SETS => m.working_sets = !m.working_sets,
                            CMD_AREA_SYSTEM_CACHE => m.system_file_cache = !m.system_file_cache,
                            CMD_AREA_MODIFIED_PAGE => {
                                if !m.modified_page_list {
                                    action = Some(PendingAction::ConfirmEnableAggressiveArea(
                                        AggressiveArea::ModifiedPageList,
                                    ));
                                    return;
                                }
                                m.modified_page_list = false;
                            }
                            CMD_AREA_STANDBY => {
                                if !m.standby_list {
                                    action = Some(PendingAction::ConfirmEnableAggressiveArea(
                                        AggressiveArea::StandbyList,
                                    ));
                                    return;
                                }
                                m.standby_list = false;
                            }
                            CMD_AREA_STANDBY_LOW => m.standby_list_low = !m.standby_list_low,
                            CMD_AREA_MODIFIED_FILE => {
                                m.modified_file_cache = !m.modified_file_cache
                            }
                            CMD_AREA_REGISTRY_CACHE => m.registry_cache = !m.registry_cache,
                            CMD_AREA_COMBINE_LISTS => {
                                m.combine_memory_lists = !m.combine_memory_lists
                            }
                            _ => {}
                        }
                        let _ = state.config.save();
                        inv_hwnd = state.visible_flyout_hwnd();
                    }
                }
            });
        }
        CMD_THRESH_OFF => {
            APP_STATE.with(|cell| {
                if let Ok(mut guard) = cell.try_borrow_mut() {
                    if let Some(state) = guard.as_mut() {
                        state.config.auto_clean_enabled = false;
                        let _ = state.config.save();
                        inv_hwnd = state.visible_flyout_hwnd();
                    }
                }
            });
        }
        c if (CMD_THRESH_BASE..CMD_THRESH_BASE + MENU_THRESHOLD_PRESETS.len()).contains(&c) => {
            let val = MENU_THRESHOLD_PRESETS[c - CMD_THRESH_BASE];
            APP_STATE.with(|cell| {
                if let Ok(mut guard) = cell.try_borrow_mut() {
                    if let Some(state) = guard.as_mut() {
                        state.config.auto_clean_enabled = true;
                        state.config.auto_clean_percent = val;
                        let _ = state.config.save();
                        inv_hwnd = state.visible_flyout_hwnd();
                    }
                }
            });
        }
        CMD_INTERVAL_OFF => {
            APP_STATE.with(|cell| {
                if let Ok(mut guard) = cell.try_borrow_mut() {
                    if let Some(state) = guard.as_mut() {
                        state.config.auto_clean_interval_enabled = false;
                        let _ = state.config.save();
                        inv_hwnd = state.visible_flyout_hwnd();
                    }
                }
            });
        }
        c if (CMD_INTERVAL_BASE..CMD_INTERVAL_BASE + MENU_INTERVAL_PRESETS.len()).contains(&c) => {
            let val = MENU_INTERVAL_PRESETS[c - CMD_INTERVAL_BASE];
            APP_STATE.with(|cell| {
                if let Ok(mut guard) = cell.try_borrow_mut() {
                    if let Some(state) = guard.as_mut() {
                        state.config.auto_clean_interval_enabled = true;
                        state.config.auto_clean_interval_min = val;
                        state.last_interval_clean = Instant::now();
                        let _ = state.config.save();
                        inv_hwnd = state.visible_flyout_hwnd();
                    }
                }
            });
        }
        _ => {}
    }

    if let Some(h) = inv_hwnd {
        invalidate_hwnd(h);
    }
    if let Some(act) = action {
        execute_action(act);
    }
}

fn show_context_menu(hwnd: HWND, elevated: bool, cfg: &AppConfig, s: &Strings) -> usize {
    unsafe {
        let Ok(menu) = CreatePopupMenu() else {
            return 0;
        };
        let Ok(sub_areas) = CreatePopupMenu() else {
            let _ = DestroyMenu(menu);
            return 0;
        };
        let Ok(sub_thresh) = CreatePopupMenu() else {
            let _ = DestroyMenu(sub_areas);
            let _ = DestroyMenu(menu);
            return 0;
        };
        let Ok(sub_interval) = CreatePopupMenu() else {
            let _ = DestroyMenu(sub_thresh);
            let _ = DestroyMenu(sub_areas);
            let _ = DestroyMenu(menu);
            return 0;
        };

        let append_checked = |m, id, text: &str, checked: bool| {
            let w = wide_z(text);
            let flags = MF_STRING | if checked { MF_CHECKED } else { MF_UNCHECKED };
            let _ = AppendMenuW(m, flags, id, PCWSTR(w.as_ptr()));
        };

        let clean_w = wide_z(s.menu_clean);
        let _ = AppendMenuW(menu, MF_STRING, CMD_CLEAN, PCWSTR(clean_w.as_ptr()));
        let _ = AppendMenuW(menu, MF_SEPARATOR, 0, None);

        let mask = &cfg.clean_mask;
        append_checked(
            sub_areas,
            CMD_AREA_WORKING_SETS,
            s.area_working_set,
            mask.working_sets,
        );
        append_checked(
            sub_areas,
            CMD_AREA_SYSTEM_CACHE,
            s.area_system_cache,
            mask.system_file_cache,
        );
        append_checked(
            sub_areas,
            CMD_AREA_STANDBY_LOW,
            s.area_standby_low,
            mask.standby_list_low,
        );
        append_checked(
            sub_areas,
            CMD_AREA_MODIFIED_FILE,
            s.area_modified_file,
            mask.modified_file_cache,
        );
        append_checked(
            sub_areas,
            CMD_AREA_REGISTRY_CACHE,
            s.area_registry_cache,
            mask.registry_cache,
        );
        append_checked(
            sub_areas,
            CMD_AREA_COMBINE_LISTS,
            s.area_combine_lists,
            mask.combine_memory_lists,
        );
        append_checked(sub_areas, CMD_AREA_STANDBY, s.area_standby, mask.standby_list);
        append_checked(
            sub_areas,
            CMD_AREA_MODIFIED_PAGE,
            s.area_modified_page,
            mask.modified_page_list,
        );
        let areas_w = wide_z(s.menu_areas);
        let _ = AppendMenuW(menu, MF_POPUP, sub_areas.0 as usize, PCWSTR(areas_w.as_ptr()));

        append_checked(
            sub_thresh,
            CMD_THRESH_OFF,
            s.menu_disabled,
            !cfg.auto_clean_enabled,
        );
        let _ = AppendMenuW(sub_thresh, MF_SEPARATOR, 0, None);
        for (i, &pct) in MENU_THRESHOLD_PRESETS.iter().enumerate() {
            append_checked(
                sub_thresh,
                CMD_THRESH_BASE + i,
                &format!("{pct}%"),
                cfg.auto_clean_enabled && cfg.auto_clean_percent == pct,
            );
        }
        let thresh_w = wide_z(s.menu_when_above);
        let _ = AppendMenuW(
            menu,
            MF_POPUP,
            sub_thresh.0 as usize,
            PCWSTR(thresh_w.as_ptr()),
        );

        append_checked(
            sub_interval,
            CMD_INTERVAL_OFF,
            s.menu_disabled,
            !cfg.auto_clean_interval_enabled,
        );
        let _ = AppendMenuW(sub_interval, MF_SEPARATOR, 0, None);
        for (i, &mins) in MENU_INTERVAL_PRESETS.iter().enumerate() {
            append_checked(
                sub_interval,
                CMD_INTERVAL_BASE + i,
                &format!("{mins} {}", s.unit_minutes),
                cfg.auto_clean_interval_enabled && cfg.auto_clean_interval_min == mins,
            );
        }
        let interval_w = wide_z(s.menu_interval);
        let _ = AppendMenuW(
            menu,
            MF_POPUP,
            sub_interval.0 as usize,
            PCWSTR(interval_w.as_ptr()),
        );

        let _ = AppendMenuW(menu, MF_SEPARATOR, 0, None);

        let settings_w = wide_z(s.menu_settings);
        let _ = AppendMenuW(menu, MF_STRING, CMD_SETTINGS, PCWSTR(settings_w.as_ptr()));
        if !elevated {
            let elevate_w = wide_z(s.menu_elevate);
            let _ = AppendMenuW(menu, MF_STRING, CMD_ELEVATE, PCWSTR(elevate_w.as_ptr()));
        }
        let _ = AppendMenuW(menu, MF_SEPARATOR, 0, None);
        let exit_w = wide_z(s.menu_exit);
        let _ = AppendMenuW(menu, MF_STRING, CMD_EXIT, PCWSTR(exit_w.as_ptr()));

        let mut pt = POINT::default();
        let _ = GetCursorPos(&mut pt);
        let monitor = MonitorFromPoint(pt, MONITOR_DEFAULTTONEAREST);
        let mut mi = MONITORINFO {
            cbSize: size_of::<MONITORINFO>() as u32,
            ..Default::default()
        };
        let (x, y, align) = if GetMonitorInfoW(monitor, &mut mi).as_bool() {
            let work = mi.rcWork;
            let cx = pt.x.clamp(work.left, work.right);
            if pt.y >= work.bottom {
                (cx, work.bottom, TPM_BOTTOMALIGN)
            } else if pt.y <= work.top {
                (cx, work.top, TPM_TOPALIGN)
            } else {
                (cx, pt.y, TPM_BOTTOMALIGN)
            }
        } else {
            (pt.x, pt.y, TPM_BOTTOMALIGN)
        };

        let _ = SetWindowPos(
            hwnd,
            HWND_TOPMOST,
            0,
            0,
            0,
            0,
            SWP_NOACTIVATE | SWP_NOMOVE | SWP_NOSIZE,
        );
        let _ = SetForegroundWindow(hwnd);
        let picked = TrackPopupMenuEx(
            menu,
            (TPM_RETURNCMD | TPM_RIGHTBUTTON | TPM_WORKAREA | TPM_LEFTALIGN | align).0,
            x,
            y,
            hwnd,
            None,
        );
        let _ = PostMessageW(hwnd, WM_NULL, WPARAM(0), LPARAM(0));
        let _ = DestroyMenu(menu);
        picked.0 as usize
    }
}

fn loword(val: usize) -> i16 {
    (val & 0xFFFF) as u16 as i16
}

fn hiword(val: usize) -> i16 {
    ((val >> 16) & 0xFFFF) as u16 as i16
}

fn map_tray_click_action(act: TrayClickAction) -> Option<PendingAction> {
    match act {
        TrayClickAction::ShowFlyout => Some(PendingAction::ToggleFlyout),
        TrayClickAction::CleanMemory => Some(PendingAction::CleanNow {
            manual: true,
            from_tray: true,
        }),
        TrayClickAction::None => None,
    }
}

unsafe extern "system" fn tray_wnd_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    let taskbar_created = APP_STATE.with(|cell| {
        cell.try_borrow()
            .ok()
            .and_then(|g| g.as_ref().map(|s| s.taskbar_created_msg))
            .unwrap_or(0)
    });
    if taskbar_created != 0 && msg == taskbar_created {
        APP_STATE.with(|cell| {
            if let Ok(mut guard) = cell.try_borrow_mut() {
                if let Some(state) = guard.as_mut() {
                    state.update_tray(true);
                }
            }
        });
        return LRESULT(0);
    }

    match msg {
        WM_TRAY_ICON => {
            let mouse_msg = (lparam.0 & 0xFFFF) as u32;
            let action = match mouse_msg {
                WM_LBUTTONUP => APP_STATE.with(|cell| {
                    cell.try_borrow().ok().and_then(|g| {
                        g.as_ref()
                            .and_then(|s| map_tray_click_action(s.config.tray_left_click))
                    })
                }),
                WM_MBUTTONUP => APP_STATE.with(|cell| {
                    cell.try_borrow().ok().and_then(|g| {
                        g.as_ref()
                            .and_then(|s| map_tray_click_action(s.config.tray_middle_click))
                    })
                }),
                WM_RBUTTONUP => Some(PendingAction::ShowContextMenu),
                _ => None,
            };
            if let Some(act) = action {
                execute_action(act);
            }
            LRESULT(0)
        }
        WM_CLEAN_DONE => {
            let completion = {
                let mut slot = CLEAN_RESULT_SLOT
                    .lock()
                    .unwrap_or_else(|e| e.into_inner());
                slot.take()
            };
            if let Some(comp) = completion {
                let outcome = APP_STATE.with(|cell| {
                    let Ok(mut guard) = cell.try_borrow_mut() else {
                        return None;
                    };
                    guard.as_mut().map(|state| state.finish_clean(comp))
                });
                if let Some((vis, follow_up, should_trim)) = outcome {
                    if let Some(h) = vis {
                        invalidate_hwnd(h);
                    } else if should_trim {
                        trim_working_set();
                    }
                    if let Some(next) = follow_up {
                        execute_action(next);
                    }
                }
            }
            LRESULT(0)
        }
        WM_TIMER => {
            if wparam.0 == TIMER_OPEN_ON_START_ID {
                let _ = KillTimer(hwnd, TIMER_OPEN_ON_START_ID);
                let target = APP_STATE.with(|cell| {
                    cell.try_borrow()
                        .ok()
                        .and_then(|g| {
                            g.as_ref()
                                .map(|s| (s.flyout.hwnd, s.flyout.view, s.dark_apps))
                        })
                });
                if let Some((flyout_hwnd, view, dark_apps)) = target {
                    reveal_flyout_with_paint(flyout_hwnd, view, dark_apps, true);
                }
            } else if wparam.0 == TIMER_REFRESH_ID {
                let inv_hwnd = APP_STATE.with(|cell| {
                    let Ok(mut guard) = cell.try_borrow_mut() else {
                        return None;
                    };
                    let state = guard.as_mut()?;
                    state.refresh_stats();
                    let _ = state.maybe_auto_clean();
                    state.update_tray(false);
                    state.visible_flyout_hwnd()
                });
                if let Some(h) = inv_hwnd {
                    invalidate_hwnd(h);
                }
            }
            LRESULT(0)
        }
        WM_SETTINGCHANGE => {
            enable_dark_mode_menus();
            let inv_hwnd = APP_STATE.with(|cell| {
                let Ok(mut guard) = cell.try_borrow_mut() else {
                    return None;
                };
                let state = guard.as_mut()?;
                let dark_tb = query_is_dark_taskbar();
                let dark_ap = query_is_dark_apps();
                if dark_tb != state.dark_taskbar || dark_ap != state.dark_apps {
                    state.dark_taskbar = dark_tb;
                    state.dark_apps = dark_ap;
                    state.flyout.apply_theme(dark_ap);
                    state.update_tray(false);
                    return state.visible_flyout_hwnd();
                }
                None
            });
            if let Some(h) = inv_hwnd {
                invalidate_hwnd(h);
            }
            DefWindowProcW(hwnd, msg, wparam, lparam)
        }
        WM_DESTROY => {
            stop_anim_pacer();
            let _ = KillTimer(hwnd, TIMER_REFRESH_ID);
            let _ = KillTimer(hwnd, TIMER_OPEN_ON_START_ID);
            APP_STATE.with(|cell| {
                if let Ok(mut guard) = cell.try_borrow_mut() {
                    if let Some(state) = guard.as_mut() {
                        state.remove_tray_icon();
                    }
                }
            });
            PostQuitMessage(0);
            LRESULT(0)
        }
        _ => DefWindowProcW(hwnd, msg, wparam, lparam),
    }
}

unsafe extern "system" fn flyout_wnd_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    match msg {
        WM_ANIM_TICK => {
            ANIM_TICK_PENDING.store(false, Ordering::Release);
            {
                enum AnimStep {
                    Move { offset_y: f32, height: f32, finished: bool },
                    HideFinished { target_offset_y: f32, height: f32 },
                    Resize { height: f32, finished: bool },
                }
                let (step, settings_needs_paint, keep_settings_pacer) = APP_STATE.with(|cell| {
                    let Ok(mut guard) = cell.try_borrow_mut() else {
                        return (None, false, false);
                    };
                    let Some(state) = guard.as_mut() else {
                        return (None, false, false);
                    };
                    let (s_paint, s_keep) = if state.flyout.view == FlyoutView::Settings
                        && state.flyout.settings.has_active_anim()
                    {
                        let still_tab = state.flyout.settings.sample_tab_anim().is_some();
                        let still_dd = state.flyout.settings.dropdown_anim.as_ref().is_some_and(
                            |a| {
                                a.started_at.elapsed().as_secs_f32() * 1000.0
                                    < a.duration_ms as f32
                            },
                        );
                        if !still_dd {
                            let _ = state.flyout.settings.sample_dropdown_anim();
                        }
                        (true, still_tab || still_dd)
                    } else {
                        (false, false)
                    };
                    let anim_step = state.flyout.anim.take().map(|anim| match anim {
                        FlyoutAnim::SlideIn {
                            start_offset_y,
                            started_at,
                            duration_ms,
                        } => {
                            let t = (started_at.elapsed().as_secs_f32()
                                / (duration_ms as f32 / 1000.0))
                                .clamp(0.0, 1.0);
                            let eased = 1.0 - (1.0 - t).powi(4);
                            let off = start_offset_y * (1.0 - eased);
                            let finished = t >= 1.0;
                            state.flyout.current_offset_y_dip = if finished { 0.0 } else { off };
                            if !finished {
                                state.flyout.anim = Some(FlyoutAnim::SlideIn {
                                    start_offset_y,
                                    started_at,
                                    duration_ms,
                                });
                            }
                            AnimStep::Move {
                                offset_y: state.flyout.current_offset_y_dip,
                                height: state.flyout.current_height_dip,
                                finished,
                            }
                        }
                        FlyoutAnim::SlideOut {
                            start_offset_y,
                            target_offset_y,
                            started_at,
                            duration_ms,
                        } => {
                            let t = (started_at.elapsed().as_secs_f32()
                                / (duration_ms as f32 / 1000.0))
                                .clamp(0.0, 1.0);
                            let eased = t * t;
                            let off = start_offset_y + (target_offset_y - start_offset_y) * eased;
                            let finished = t >= 1.0;
                            if finished {
                                let height = state.flyout.current_height_dip;
                                state.flyout.release_render_target();
                                AnimStep::HideFinished {
                                    target_offset_y,
                                    height,
                                }
                            } else {
                                state.flyout.current_offset_y_dip = off;
                                state.flyout.anim = Some(FlyoutAnim::SlideOut {
                                    start_offset_y,
                                    target_offset_y,
                                    started_at,
                                    duration_ms,
                                });
                                AnimStep::Move {
                                    offset_y: off,
                                    height: state.flyout.current_height_dip,
                                    finished: false,
                                }
                            }
                        }
                        FlyoutAnim::ResizeHeight {
                            start_h,
                            target_h,
                            started_at,
                            duration_ms,
                        } => {
                            let t = (started_at.elapsed().as_secs_f32()
                                / (duration_ms as f32 / 1000.0))
                                .clamp(0.0, 1.0);
                            let eased = 1.0 - (1.0 - t).powi(3);
                            let next_h = start_h + (target_h - start_h) * eased;
                            let finished = t >= 1.0;
                            state.flyout.current_height_dip = if finished { target_h } else { next_h };
                            if !finished {
                                state.flyout.anim = Some(FlyoutAnim::ResizeHeight {
                                    start_h,
                                    target_h,
                                    started_at,
                                    duration_ms,
                                });
                            }
                            AnimStep::Resize {
                                height: state.flyout.current_height_dip,
                                finished,
                            }
                        }
                    });
                    (anim_step, s_paint, s_keep)
                });
                match step {
                    Some(AnimStep::Move {
                        offset_y,
                        height,
                        finished,
                    }) => {
                        if finished && !keep_settings_pacer {
                            stop_anim_pacer();
                        }
                        FlyoutWindow::move_anchored_offset_fast_hwnd(
                            hwnd,
                            FLYOUT_WIDTH_DIP,
                            height,
                            offset_y,
                        );
                    }
                    Some(AnimStep::HideFinished {
                        target_offset_y,
                        height,
                    }) => {
                        stop_anim_pacer();
                        FlyoutWindow::move_anchored_offset_fast_hwnd(
                            hwnd,
                            FLYOUT_WIDTH_DIP,
                            height,
                            target_offset_y,
                        );
                        FlyoutWindow::hide_hwnd(hwnd);
                        trim_working_set();
                        let pending_clean = APP_STATE.with(|cell| {
                            cell.try_borrow_mut()
                                .ok()
                                .and_then(|mut g| {
                                    g.as_mut()
                                        .and_then(|s| s.pending_clean_after_slide_out.take())
                                })
                        });
                        if let Some(manual) = pending_clean {
                            execute_action(PendingAction::CleanNow {
                                manual,
                                from_tray: false,
                            });
                        }
                    }
                    Some(AnimStep::Resize { height, finished }) => {
                        if finished && !keep_settings_pacer {
                            stop_anim_pacer();
                        }
                        if let Some((w, h, dpi)) =
                            FlyoutWindow::resize_and_anchor_hwnd(hwnd, FLYOUT_WIDTH_DIP, height)
                        {
                            APP_STATE.with(|cell| {
                                if let Ok(mut guard) = cell.try_borrow_mut() {
                                    if let Some(state) = guard.as_mut() {
                                        state.flyout.sync_render_target_size(w, h, dpi);
                                    }
                                }
                            });
                        }
                        invalidate_hwnd(hwnd);
                    }
                    None => {
                        if !keep_settings_pacer {
                            stop_anim_pacer();
                        }
                    }
                }
                if settings_needs_paint {
                    invalidate_hwnd(hwnd);
                }
            }
            LRESULT(0)
        }
        WM_SIZE => {
            let w = (lparam.0 & 0xFFFF) as u32;
            let h = ((lparam.0 >> 16) & 0xFFFF) as u32;
            if w > 0 && h > 0 {
                let dpi = GetDpiForWindow(hwnd).max(96);
                APP_STATE.with(|cell| {
                    if let Ok(mut guard) = cell.try_borrow_mut() {
                        if let Some(state) = guard.as_mut() {
                            state.flyout.sync_render_target_size(w, h, dpi);
                        }
                    }
                });
            }
            LRESULT(0)
        }
        WM_ERASEBKGND => LRESULT(1),
        WM_SETCURSOR => {
            if (lparam.0 & 0xFFFF) as u32 == HTCLIENT {
                let cursor_id = APP_STATE.with(|cell| {
                    let Ok(guard) = cell.try_borrow() else {
                        return IDC_ARROW;
                    };
                    let Some(state) = guard.as_ref() else {
                        return IDC_ARROW;
                    };
                    match state.flyout.view {
                        FlyoutView::Overview => {
                            if state.clean_in_progress
                                && state.flyout.hover == Some(FlyoutPaintTarget::CleanButton)
                            {
                                IDC_ARROW
                            } else if state.flyout.hover.is_some() {
                                IDC_HAND
                            } else {
                                IDC_ARROW
                            }
                        }
                        FlyoutView::Settings => match state.flyout.settings.hover {
                            Some(SettingsHit::EditField(_)) => IDC_IBEAM,
                            Some(_) => IDC_HAND,
                            None => IDC_ARROW,
                        },
                    }
                });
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
            APP_STATE.with(|cell| {
                if let Ok(mut guard) = cell.try_borrow_mut() {
                    if let Some(state) = guard.as_mut() {
                        state.paint_flyout();
                    }
                }
            });
            let _ = EndPaint(hwnd, &ps);
            LRESULT(0)
        }
        WM_MOUSEMOVE => {
            let x_px = loword(lparam.0 as usize) as f32;
            let y_px = hiword(lparam.0 as usize) as f32;
            let should_invalidate = APP_STATE.with(|cell| {
                let Ok(mut guard) = cell.try_borrow_mut() else {
                    return false;
                };
                let Some(state) = guard.as_mut() else {
                    return false;
                };
                let scale = state.flyout.dpi.max(96) as f32 / 96.0;
                match state.flyout.view {
                    FlyoutView::Overview => {
                        let new_hover = hit_test(x_px / scale, y_px / scale);
                        if new_hover != state.flyout.hover {
                            state.flyout.hover = new_hover;
                            true
                        } else {
                            false
                        }
                    }
                    FlyoutView::Settings => {
                        let new_hover = settings_hit_test(
                            state.flyout.settings.tab,
                            state.flyout.settings.open_dropdown,
                            x_px / scale,
                            y_px / scale,
                        );
                        if new_hover != state.flyout.settings.hover {
                            state.flyout.settings.hover = new_hover;
                            true
                        } else {
                            false
                        }
                    }
                }
            });
            if should_invalidate {
                invalidate_hwnd(hwnd);
            }
            LRESULT(0)
        }
        WM_LBUTTONDOWN => {
            let x_px = loword(lparam.0 as usize) as f32;
            let y_px = hiword(lparam.0 as usize) as f32;
            let should_invalidate = APP_STATE.with(|cell| {
                let Ok(mut guard) = cell.try_borrow_mut() else {
                    return false;
                };
                let Some(state) = guard.as_mut() else {
                    return false;
                };
                let scale = state.flyout.dpi.max(96) as f32 / 96.0;
                match state.flyout.view {
                    FlyoutView::Overview => {
                        let hit = hit_test(x_px / scale, y_px / scale);
                        if hit == Some(FlyoutPaintTarget::CleanButton) && state.clean_in_progress {
                            state.flyout.pressed = None;
                            return false;
                        }
                        state.flyout.pressed = hit;
                        true
                    }
                    FlyoutView::Settings => {
                        let hit = settings_hit_test(
                            state.flyout.settings.tab,
                            state.flyout.settings.open_dropdown,
                            x_px / scale,
                            y_px / scale,
                        );
                        state.flyout.settings.focus_visible = false;
                        state.flyout.settings.focused = hit;
                        state.flyout.settings.pressed = hit;
                        if hit.is_none() {
                            let closed_dd = state.flyout.settings.set_open_dropdown(None);
                            let committed = state.commit_numeric_edit();
                            return closed_dd || committed;
                        }
                        true
                    }
                }
            });
            if should_invalidate {
                invalidate_and_pace_if_needed(hwnd);
            }
            LRESULT(0)
        }
        WM_LBUTTONUP => {
            let x_px = loword(lparam.0 as usize) as f32;
            let y_px = hiword(lparam.0 as usize) as f32;
            let (inv_hwnd, action) = APP_STATE.with(|cell| {
                let Ok(mut guard) = cell.try_borrow_mut() else {
                    return (None, None);
                };
                let Some(state) = guard.as_mut() else {
                    return (None, None);
                };
                let scale = state.flyout.dpi.max(96) as f32 / 96.0;
                match state.flyout.view {
                    FlyoutView::Overview => {
                        let hit = hit_test(x_px / scale, y_px / scale);
                        let pressed = state.flyout.pressed.take();
                        if let (Some(target), true) = (hit, hit == pressed) {
                            let (h, a) = state.handle_flyout_click(target);
                            (h.or(Some(hwnd)), a)
                        } else {
                            (Some(hwnd), None)
                        }
                    }
                    FlyoutView::Settings => {
                        let hit = settings_hit_test(
                            state.flyout.settings.tab,
                            state.flyout.settings.open_dropdown,
                            x_px / scale,
                            y_px / scale,
                        );
                        let pressed = state.flyout.settings.pressed.take();
                        if let (Some(target), true) = (hit, hit == pressed) {
                            state.handle_settings_click(target)
                        } else {
                            (Some(hwnd), None)
                        }
                    }
                }
            });
            if let Some(h) = inv_hwnd {
                invalidate_and_pace_if_needed(h);
            }
            if let Some(act) = action {
                execute_action(act);
            }
            LRESULT(0)
        }
        WM_RBUTTONUP => {
            let x_px = loword(lparam.0 as usize) as f32;
            let y_px = hiword(lparam.0 as usize) as f32;
            let should_inv = APP_STATE.with(|cell| {
                let Ok(mut guard) = cell.try_borrow_mut() else {
                    return false;
                };
                let Some(state) = guard.as_mut() else {
                    return false;
                };
                if state.flyout.view != FlyoutView::Settings {
                    return false;
                }
                let scale = state.flyout.dpi.max(96) as f32 / 96.0;
                if settings_hit_test(
                    state.flyout.settings.tab,
                    state.flyout.settings.open_dropdown,
                    x_px / scale,
                    y_px / scale,
                ) == Some(SettingsHit::PickColorText)
                {
                    state.config.color_text = COLOR_TEXT_AUTO;
                    let _ = state.config.save();
                    state.update_tray(false);
                    true
                } else {
                    false
                }
            });
            if should_inv {
                invalidate_hwnd(hwnd);
            }
            LRESULT(0)
        }
        WM_CHAR => {
            let ch_u16 = (wparam.0 & 0xFFFF) as u16;
            let should_inv = APP_STATE.with(|cell| {
                let Ok(mut guard) = cell.try_borrow_mut() else {
                    return false;
                };
                let Some(state) = guard.as_mut() else {
                    return false;
                };
                if state.flyout.view != FlyoutView::Settings {
                    return false;
                }
                match char::from_u32(ch_u16 as u32) {
                    Some(c @ '0'..='9') => {
                        if state.flyout.settings.editing_field.is_none() {
                            if let Some(SettingsHit::EditField(field)) =
                                state.flyout.settings.focused
                            {
                                state.flyout.settings.editing_field = Some(field);
                                state.flyout.settings.edit_buffer = c.to_string();
                                state.flyout.settings.edit_select_all = false;
                                state.flyout.settings.focus_visible = true;
                                return true;
                            }
                            return false;
                        }
                        if state.flyout.settings.edit_select_all {
                            state.flyout.settings.edit_buffer.clear();
                            state.flyout.settings.edit_select_all = false;
                        }
                        if state.flyout.settings.edit_buffer.len() < 4 {
                            state.flyout.settings.edit_buffer.push(c);
                        }
                        true
                    }
                    Some('\x08') => {
                        if state.flyout.settings.editing_field.is_none() {
                            return false;
                        }
                        if state.flyout.settings.edit_select_all {
                            state.flyout.settings.edit_buffer.clear();
                            state.flyout.settings.edit_select_all = false;
                        } else {
                            state.flyout.settings.edit_buffer.pop();
                        }
                        true
                    }
                    _ => false,
                }
            });
            if should_inv {
                invalidate_hwnd(hwnd);
            }
            LRESULT(0)
        }
        WM_KEYDOWN => {
            let vk = wparam.0 as u16;
            let view = APP_STATE.with(|cell| {
                cell.try_borrow()
                    .ok()
                    .and_then(|g| g.as_ref().map(|s| s.flyout.view))
                    .unwrap_or(FlyoutView::Overview)
            });

            if view == FlyoutView::Overview {
                if vk == VK_ESCAPE.0 {
                    begin_flyout_slide_out(hwnd);
                    return LRESULT(0);
                }
                return DefWindowProcW(hwnd, msg, wparam, lparam);
            }

            let shift = (GetKeyState(VK_SHIFT.0 as i32) as u16 & 0x8000) != 0;
            let ctrl = (GetKeyState(VK_CONTROL.0 as i32) as u16 & 0x8000) != 0;

            if vk == VK_ESCAPE.0 {
                let consumed = APP_STATE.with(|cell| {
                    let Ok(mut guard) = cell.try_borrow_mut() else {
                        return false;
                    };
                    let Some(state) = guard.as_mut() else {
                        return false;
                    };
                    if state.flyout.settings.editing_field.is_some() {
                        state.flyout.settings.editing_field = None;
                        state.flyout.settings.edit_buffer.clear();
                        state.flyout.settings.edit_select_all = false;
                        return true;
                    }
                    if let Some(dd) = state.flyout.settings.open_dropdown {
                        let _ = state.flyout.settings.set_open_dropdown(None);
                        state.flyout.settings.focused = Some(SettingsHit::ToggleDropdown(dd));
                        state.flyout.settings.focus_visible = true;
                        return true;
                    }
                    false
                });
                if consumed {
                    invalidate_and_pace_if_needed(hwnd);
                } else {
                    execute_action(PendingAction::BackToOverview);
                }
                return LRESULT(0);
            }

            if vk == VK_TAB.0 {
                let changed = APP_STATE.with(|cell| {
                    let Ok(mut guard) = cell.try_borrow_mut() else {
                        return false;
                    };
                    let Some(state) = guard.as_mut() else {
                        return false;
                    };
                    let _ = state.commit_numeric_edit();
                    if ctrl {
                        let tabs = [
                            SettingsTab::General,
                            SettingsTab::Cleaning,
                            SettingsTab::Tray,
                        ];
                        let cur_idx = tabs
                            .iter()
                            .position(|&t| t == state.flyout.settings.tab)
                            .unwrap_or(0);
                        let next_idx = if shift {
                            (cur_idx + tabs.len() - 1) % tabs.len()
                        } else {
                            (cur_idx + 1) % tabs.len()
                        };
                        let new_tab = tabs[next_idx];
                        let _ = state.flyout.settings.switch_tab(new_tab);
                        state.flyout.settings.focused = Some(SettingsHit::Tab(new_tab));
                        state.flyout.settings.focus_visible = true;
                        return true;
                    }
                    let targets = focusable_targets(
                        state.flyout.settings.tab,
                        state.flyout.settings.open_dropdown,
                    );
                    if targets.is_empty() {
                        return false;
                    }
                    let next = match state
                        .flyout
                        .settings
                        .focused
                        .and_then(|f| targets.iter().position(|&t| t == f))
                    {
                        Some(idx) if shift => targets[(idx + targets.len() - 1) % targets.len()],
                        Some(idx) => targets[(idx + 1) % targets.len()],
                        None if shift => targets[targets.len() - 1],
                        None => targets[0],
                    };
                    state.flyout.settings.focused = Some(next);
                    state.flyout.settings.focus_visible = true;
                    true
                });
                if changed {
                    invalidate_and_pace_if_needed(hwnd);
                }
                return LRESULT(0);
            }

            if vk == VK_UP.0 || vk == VK_DOWN.0 {
                let is_up = vk == VK_UP.0;
                let changed = APP_STATE.with(|cell| {
                    let Ok(mut guard) = cell.try_borrow_mut() else {
                        return false;
                    };
                    let Some(state) = guard.as_mut() else {
                        return false;
                    };
                    if let Some(field) = state.flyout.settings.editing_field {
                        let delta = if is_up { 1i32 } else { -1i32 };
                        let cur = state
                            .flyout
                            .settings
                            .edit_buffer
                            .trim()
                            .parse::<i32>()
                            .unwrap_or_else(|_| {
                                state
                                    .current_field_value(field)
                                    .parse::<i32>()
                                    .unwrap_or(0)
                            });
                        let mut update_tray = false;
                        let new_val = match field {
                            NumericField::AutoThreshold => {
                                let v = (cur + delta).clamp(10, 99) as u8;
                                state.config.auto_clean_percent = v;
                                v as u32
                            }
                            NumericField::AutoInterval => {
                                let v = (cur + delta).clamp(1, 1440) as u32;
                                state.config.auto_clean_interval_min = v;
                                state.last_interval_clean = Instant::now();
                                v
                            }
                            NumericField::WarnThreshold => {
                                let v = (cur + delta).clamp(10, 95) as u8;
                                state.config.warning_percent = v;
                                state.config.sanitize();
                                update_tray = true;
                                state.config.warning_percent as u32
                            }
                            NumericField::DangerThreshold => {
                                let min_d = state.config.warning_percent as i32;
                                let v = (cur + delta).clamp(min_d, 99) as u8;
                                state.config.danger_percent = v;
                                state.config.sanitize();
                                update_tray = true;
                                state.config.danger_percent as u32
                            }
                        };
                        state.flyout.settings.edit_buffer = new_val.to_string();
                        state.flyout.settings.edit_select_all = false;
                        let _ = state.config.save();
                        if update_tray {
                            state.update_tray(false);
                        }
                        return true;
                    }
                    if state.flyout.settings.open_dropdown.is_some() {
                        let targets = focusable_targets(
                            state.flyout.settings.tab,
                            state.flyout.settings.open_dropdown,
                        );
                        if targets.is_empty() {
                            return false;
                        }
                        let next = match state
                            .flyout
                            .settings
                            .focused
                            .and_then(|f| targets.iter().position(|&t| t == f))
                        {
                            Some(idx) if is_up => {
                                targets[(idx + targets.len() - 1) % targets.len()]
                            }
                            Some(idx) => targets[(idx + 1) % targets.len()],
                            None if is_up => targets[targets.len() - 1],
                            None => targets[0],
                        };
                        state.flyout.settings.focused = Some(next);
                        state.flyout.settings.focus_visible = true;
                        return true;
                    }
                    let targets = focusable_targets(state.flyout.settings.tab, None);
                    if targets.is_empty() {
                        return false;
                    }
                    let next = match state
                        .flyout
                        .settings
                        .focused
                        .and_then(|f| targets.iter().position(|&t| t == f))
                    {
                        Some(idx) if is_up => targets[(idx + targets.len() - 1) % targets.len()],
                        Some(idx) => targets[(idx + 1) % targets.len()],
                        None if is_up => targets[targets.len() - 1],
                        None => targets[0],
                    };
                    state.flyout.settings.focused = Some(next);
                    state.flyout.settings.focus_visible = true;
                    true
                });
                if changed {
                    invalidate_hwnd(hwnd);
                }
                return LRESULT(0);
            }

            if vk == VK_LEFT.0 || vk == VK_RIGHT.0 {
                let is_left = vk == VK_LEFT.0;
                let (inv_hwnd, action) = APP_STATE.with(|cell| {
                    let Ok(mut guard) = cell.try_borrow_mut() else {
                        return (None, None);
                    };
                    let Some(state) = guard.as_mut() else {
                        return (None, None);
                    };
                    if state.flyout.settings.editing_field.is_some()
                        || state.flyout.settings.open_dropdown.is_some()
                    {
                        return (None, None);
                    }
                    if let Some(SettingsHit::EditField(field)) = state.flyout.settings.focused {
                        let step_hit = match (field, is_left) {
                            (NumericField::AutoThreshold, true) => SettingsHit::DecAutoThreshold,
                            (NumericField::AutoThreshold, false) => SettingsHit::IncAutoThreshold,
                            (NumericField::AutoInterval, true) => SettingsHit::DecAutoInterval,
                            (NumericField::AutoInterval, false) => SettingsHit::IncAutoInterval,
                            (NumericField::WarnThreshold, true) => SettingsHit::DecWarnThreshold,
                            (NumericField::WarnThreshold, false) => SettingsHit::IncWarnThreshold,
                            (NumericField::DangerThreshold, true) => {
                                SettingsHit::DecDangerThreshold
                            }
                            (NumericField::DangerThreshold, false) => {
                                SettingsHit::IncDangerThreshold
                            }
                        };
                        state.flyout.settings.focus_visible = true;
                        return state.handle_settings_click(step_hit);
                    }
                    if matches!(state.flyout.settings.focused, Some(SettingsHit::Tab(_))) {
                        let tabs = [
                            SettingsTab::General,
                            SettingsTab::Cleaning,
                            SettingsTab::Tray,
                        ];
                        let cur_idx = tabs
                            .iter()
                            .position(|&t| t == state.flyout.settings.tab)
                            .unwrap_or(0);
                        let next_idx = if is_left {
                            (cur_idx + tabs.len() - 1) % tabs.len()
                        } else {
                            (cur_idx + 1) % tabs.len()
                        };
                        let new_tab = tabs[next_idx];
                        let _ = state.flyout.settings.switch_tab(new_tab);
                        state.flyout.settings.focused = Some(SettingsHit::Tab(new_tab));
                        state.flyout.settings.focus_visible = true;
                        return (Some(hwnd), None);
                    }
                    if !is_left {
                        let targets = focusable_targets(state.flyout.settings.tab, None);
                        if targets.len() > 4 {
                            state.flyout.settings.focused = Some(targets[4]);
                            state.flyout.settings.focus_visible = true;
                            return (Some(hwnd), None);
                        }
                    } else {
                        state.flyout.settings.focused =
                            Some(SettingsHit::Tab(state.flyout.settings.tab));
                        state.flyout.settings.focus_visible = true;
                        return (Some(hwnd), None);
                    }
                    (None, None)
                });
                if let Some(h) = inv_hwnd {
                    invalidate_and_pace_if_needed(h);
                }
                if let Some(act) = action {
                    execute_action(act);
                }
                return LRESULT(0);
            }

            if vk == VK_RETURN.0 || vk == VK_SPACE.0 {
                let is_enter = vk == VK_RETURN.0;
                let (inv_hwnd, action) = APP_STATE.with(|cell| {
                    let Ok(mut guard) = cell.try_borrow_mut() else {
                        return (None, None);
                    };
                    let Some(state) = guard.as_mut() else {
                        return (None, None);
                    };
                    if state.flyout.settings.editing_field.is_some() {
                        if is_enter {
                            let _ = state.commit_numeric_edit();
                            state.flyout.settings.focus_visible = true;
                            return (Some(hwnd), None);
                        }
                        return (None, None);
                    }
                    let Some(target) = state.flyout.settings.focused else {
                        return (None, None);
                    };
                    if let SettingsHit::EditField(field) = target {
                        if is_enter {
                            state.flyout.settings.editing_field = Some(field);
                            state.flyout.settings.edit_buffer = state.current_field_value(field);
                            state.flyout.settings.edit_select_all = true;
                            state.flyout.settings.focus_visible = true;
                            return (Some(hwnd), None);
                        }
                        return (None, None);
                    }
                    if let SettingsHit::ToggleDropdown(dd) = target {
                        if state.flyout.settings.open_dropdown.is_none() {
                            let _ = state.flyout.settings.set_open_dropdown(Some(dd));
                            let selected = match dd {
                                OpenDropdown::Language => {
                                    SettingsHit::SelectLanguage(state.config.language)
                                }
                                OpenDropdown::LeftClick => {
                                    SettingsHit::SelectLeftClick(state.config.tray_left_click)
                                }
                                OpenDropdown::MiddleClick => {
                                    SettingsHit::SelectMiddleClick(state.config.tray_middle_click)
                                }
                            };
                            state.flyout.settings.focused = Some(selected);
                            state.flyout.settings.focus_visible = true;
                            return (Some(hwnd), None);
                        }
                    }
                    let dd_parent = match target {
                        SettingsHit::SelectLanguage(_) => Some(OpenDropdown::Language),
                        SettingsHit::SelectLeftClick(_) => Some(OpenDropdown::LeftClick),
                        SettingsHit::SelectMiddleClick(_) => Some(OpenDropdown::MiddleClick),
                        _ => None,
                    };
                    let (h, a) = state.handle_settings_click(target);
                    if let Some(dd) = dd_parent {
                        state.flyout.settings.focused = Some(SettingsHit::ToggleDropdown(dd));
                    }
                    state.flyout.settings.focus_visible = true;
                    (h, a)
                });
                if let Some(h) = inv_hwnd {
                    invalidate_and_pace_if_needed(h);
                }
                if let Some(act) = action {
                    execute_action(act);
                }
                return LRESULT(0);
            }

            if vk == VK_DELETE.0 || vk == VK_BACK.0 {
                let changed = APP_STATE.with(|cell| {
                    let Ok(mut guard) = cell.try_borrow_mut() else {
                        return false;
                    };
                    let Some(state) = guard.as_mut() else {
                        return false;
                    };
                    if state.flyout.settings.editing_field.is_none()
                        && state.flyout.settings.focused == Some(SettingsHit::PickColorText)
                    {
                        state.config.color_text = COLOR_TEXT_AUTO;
                        let _ = state.config.save();
                        state.update_tray(false);
                        return true;
                    }
                    false
                });
                if changed {
                    invalidate_hwnd(hwnd);
                }
                return LRESULT(0);
            }

            DefWindowProcW(hwnd, msg, wparam, lparam)
        }
        WM_ACTIVATE => {
            if (wparam.0 & 0xFFFF) as u32 == WA_INACTIVE {
                let modal = APP_STATE.with(|cell| {
                    cell.try_borrow()
                        .ok()
                        .and_then(|g| g.as_ref().map(|s| s.modal_dialog_open))
                        .unwrap_or(false)
                });
                if !modal {
                    begin_flyout_slide_out(hwnd);
                }
            }
            LRESULT(0)
        }
        WM_DPICHANGED => {
            let new_dpi = ((wparam.0 & 0xFFFF) as u32).max(96);
            let suggested = &*(lparam.0 as *const RECT);
            let scale = new_dpi as f32 / 96.0;
            let h_dip = APP_STATE.with(|cell| {
                cell.try_borrow()
                    .ok()
                    .and_then(|g| g.as_ref().map(|s| s.flyout.current_height_dip))
                    .unwrap_or_else(|| FlyoutView::Overview.dimensions_dip().1)
            });
            let w = (FLYOUT_WIDTH_DIP * scale).round() as i32;
            let h = (h_dip * scale).round() as i32;
            let _ = SetWindowPos(
                hwnd,
                HWND_TOPMOST,
                suggested.left,
                suggested.top,
                w,
                h,
                SWP_NOACTIVATE,
            );
            APP_STATE.with(|cell| {
                if let Ok(mut guard) = cell.try_borrow_mut() {
                    if let Some(state) = guard.as_mut() {
                        state
                            .flyout
                            .sync_render_target_size(w as u32, h as u32, new_dpi);
                    }
                }
            });
            invalidate_hwnd(hwnd);
            LRESULT(0)
        }
        _ => DefWindowProcW(hwnd, msg, wparam, lparam),
    }
}

pub struct RunOptions {
    pub open_on_start: bool,
    pub open_settings_on_start: bool,
    pub clean_on_start: bool,
    pub set_skip_uac_on_start: Option<bool>,
    pub from_skip_uac: bool,
}

struct SingleInstanceGuard(HANDLE);

impl Drop for SingleInstanceGuard {
    fn drop(&mut self) {
        if !self.0.0.is_null() {
            unsafe {
                let _ = CloseHandle(self.0);
            }
        }
    }
}

pub fn run(options: RunOptions) -> Result<(), String> {
    unsafe {
        let mutex = CreateMutexW(None, true, w!("Local\\MemPure_SingleInstance_Mutex"))
            .map_err(|e| format!("CreateMutexW failed: {e}"))?;
        let already_running = GetLastError() == ERROR_ALREADY_EXISTS;
        let mut _guard = SingleInstanceGuard(mutex);
        if already_running
            && !options.clean_on_start
            && !options.open_on_start
            && !options.open_settings_on_start
        {
            return Ok(());
        }

        let config = AppConfig::load();
        let elevated = is_elevated();

        if !elevated
            && !already_running
            && !options.from_skip_uac
            && options.set_skip_uac_on_start.is_none()
            && config.skip_uac
        {
            drop(_guard);
            if matches!(AppConfig::try_run_skip_uac_task(), Ok(true)) {
                return Ok(());
            }
            let retry_mutex = CreateMutexW(None, true, w!("Local\\MemPure_SingleInstance_Mutex"))
                .map_err(|e| format!("CreateMutexW failed: {e}"))?;
            let retry_exists = GetLastError() == ERROR_ALREADY_EXISTS;
            _guard = SingleInstanceGuard(retry_mutex);
            if retry_exists
                && !options.clean_on_start
                && !options.open_on_start
                && !options.open_settings_on_start
            {
                return Ok(());
            }
        }

        let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
        enable_dark_mode_menus();

        let hinstance = GetModuleHandleW(None)
            .map_err(|e| format!("GetModuleHandleW failed: {e}"))?
            .into();

        let host_wc = WNDCLASSW {
            lpfnWndProc: Some(tray_wnd_proc),
            hInstance: hinstance,
            lpszClassName: TRAY_CLASS_NAME,
            hIcon: LoadIconW(hinstance, PCWSTR(1 as *const u16)).unwrap_or_default(),
            ..Default::default()
        };
        if RegisterClassW(&host_wc) == 0 {
            CoUninitialize();
            return Err("RegisterClassW(tray host) failed".to_string());
        }

        if let Err(e) = FlyoutWindow::register_class(hinstance, Some(flyout_wnd_proc)) {
            CoUninitialize();
            return Err(e);
        }

        let host_hwnd = CreateWindowExW(
            WS_EX_TOPMOST | WS_EX_TOOLWINDOW,
            TRAY_CLASS_NAME,
            w!("MemPure_Host"),
            Default::default(),
            0,
            0,
            0,
            0,
            None,
            None,
            hinstance,
            None,
        )
        .map_err(|e| format!("CreateWindowExW(host) failed: {e}"))?;

        let render_ctx = match RenderContext::new() {
            Ok(c) => c,
            Err(e) => {
                CoUninitialize();
                return Err(e);
            }
        };

        let dark_taskbar = query_is_dark_taskbar();
        let dark_apps = query_is_dark_apps();
        let mut flyout = match FlyoutWindow::create(hinstance, dark_apps) {
            Ok(f) => f,
            Err(e) => {
                CoUninitialize();
                return Err(e);
            }
        };
        let open_settings = options.open_settings_on_start;
        let open_flyout = open_settings || options.open_on_start || !config.start_minimized;
        if open_settings {
            flyout.view = FlyoutView::Settings;
            flyout.current_height_dip = SETTINGS_HEIGHT_DIP;
        }

        let stats = MemoryStats::query().unwrap_or_default();
        let taskbar_created_msg = RegisterWindowMessageW(w!("TaskbarCreated"));

        let mut state = AppState {
            host_hwnd,
            flyout,
            render_ctx,
            config,
            stats,
            last_clean: None,
            clean_in_progress: false,
            pending_clean_after_slide_out: None,
            last_auto_clean: Instant::now(),
            last_interval_clean: Instant::now(),
            last_deactivate_hide: None,
            modal_dialog_open: false,
            tray_icon: None,
            tray_key: None,
            taskbar_created_msg,
            dark_taskbar,
            dark_apps,
            is_elevated: elevated,
        };

        if let Some(target) = options.set_skip_uac_on_start {
            if state.is_elevated {
                state.config.skip_uac = target;
                let _ = state.config.sync_skip_uac_task(true);
                let _ = state.config.sync_autostart(true);
                let _ = state.config.save();
            }
        } else if state.is_elevated && state.config.skip_uac {
            let _ = state.config.sync_skip_uac_task(true);
            let _ = state.config.sync_autostart(true);
        }
        state.update_tray(true);

        let should_clean_on_start = options.clean_on_start && state.is_elevated;
        APP_STATE.with(|cell| {
            *cell.borrow_mut() = Some(state);
        });

        if should_clean_on_start {
            APP_STATE.with(|cell| {
                if let Ok(mut guard) = cell.try_borrow_mut() {
                    if let Some(state) = guard.as_mut() {
                        let _ = state.start_clean_async(false);
                    }
                }
            });
        }

        if open_flyout {
            let _ = SetTimer(host_hwnd, TIMER_OPEN_ON_START_ID, 80, None);
        } else {
            trim_working_set();
        }

        let _ = SetTimer(host_hwnd, TIMER_REFRESH_ID, TIMER_REFRESH_MS, None);

        let mut msg = MSG::default();
        while GetMessageW(&mut msg, None, 0, 0).as_bool() {
            let _ = TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }

        APP_STATE.with(|cell| {
            if let Some(mut s) = cell.borrow_mut().take() {
                s.remove_tray_icon();
            }
        });
        CoUninitialize();
    }
    Ok(())
}
