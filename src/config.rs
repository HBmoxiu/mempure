use crate::json::{escape_string, parse as parse_json};
use std::ffi::OsStr;
use std::fs::{self, OpenOptions};
use std::io::Write;
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::Command;
use windows::core::{w, PCWSTR};
use windows::Win32::System::Diagnostics::Debug::{
    SetUnhandledExceptionFilter, EXCEPTION_POINTERS,
};
use windows::Win32::System::Registry::{
    RegCloseKey, RegDeleteValueW, RegOpenKeyExW, RegSetValueExW, HKEY, HKEY_CURRENT_USER,
    KEY_SET_VALUE, REG_SZ,
};
use windows::Win32::System::SystemInformation::GetLocalTime;

const CREATE_NO_WINDOW: u32 = 0x0800_0000;
const SKIP_UAC_TASK_NAME: &str = "MemPure_SkipUAC";
const CRASH_LOG_MAX_BYTES: u64 = 256 * 1024;

/// Sentinel value for `color_text`: automatically choose crisp light/dark text contrast.
pub const COLOR_TEXT_AUTO: u32 = 0xFFFF_FFFF;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CleanMask {
    pub working_sets: bool,
    pub system_file_cache: bool,
    pub modified_page_list: bool,
    pub standby_list: bool,
    pub standby_list_low: bool,
    pub modified_file_cache: bool,
    pub registry_cache: bool,
    pub combine_memory_lists: bool,
}

impl Default for CleanMask {
    fn default() -> Self {
        Self {
            working_sets: true,
            system_file_cache: true,
            // Marked with * in UI: aggressive system-wide flushes default off.
            modified_page_list: false,
            standby_list: false,
            standby_list_low: true,
            modified_file_cache: true,
            registry_cache: true,
            combine_memory_lists: true,
        }
    }
}

impl CleanMask {
    pub fn any_enabled(&self) -> bool {
        self.working_sets
            || self.system_file_cache
            || self.modified_page_list
            || self.standby_list
            || self.standby_list_low
            || self.modified_file_cache
            || self.registry_cache
            || self.combine_memory_lists
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Language {
    #[default]
    Auto,
    ZhCn,
    ZhTw,
    EnUs,
    JaJp,
    KoKr,
    DeDe,
    RuRu,
}

impl Language {
    pub fn as_str(self) -> &'static str {
        match self {
            Language::Auto => "auto",
            Language::ZhCn => "zh_cn",
            Language::ZhTw => "zh_tw",
            Language::EnUs => "en_us",
            Language::JaJp => "ja_jp",
            Language::KoKr => "ko_kr",
            Language::DeDe => "de_de",
            Language::RuRu => "ru_ru",
        }
    }

    pub fn from_str(s: &str) -> Option<Self> {
        match s {
            "auto" => Some(Language::Auto),
            "zh_cn" => Some(Language::ZhCn),
            "zh_tw" => Some(Language::ZhTw),
            "en_us" => Some(Language::EnUs),
            "ja_jp" => Some(Language::JaJp),
            "ko_kr" => Some(Language::KoKr),
            "de_de" => Some(Language::DeDe),
            "ru_ru" => Some(Language::RuRu),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum TrayClickAction {
    #[default]
    ShowFlyout,
    CleanMemory,
    None,
}

impl TrayClickAction {
    pub fn as_str(self) -> &'static str {
        match self {
            TrayClickAction::ShowFlyout => "show_flyout",
            TrayClickAction::CleanMemory => "clean_memory",
            TrayClickAction::None => "none",
        }
    }

    pub fn from_str(s: &str) -> Option<Self> {
        match s {
            "show_flyout" => Some(TrayClickAction::ShowFlyout),
            "clean_memory" => Some(TrayClickAction::CleanMemory),
            "none" => Some(TrayClickAction::None),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AppConfig {
    // General
    pub start_with_windows: bool,
    pub start_minimized: bool,
    pub confirm_before_clean: bool,
    pub skip_uac: bool,
    pub language: Language,

    // Memory Cleaning
    pub clean_mask: CleanMask,
    pub auto_clean_enabled: bool,
    pub auto_clean_percent: u8,
    pub auto_clean_interval_enabled: bool,
    pub auto_clean_interval_min: u32,

    // Tray Icon (Windows 11 native: plain digits normally, rounded alert pill above thresholds)
    pub warning_percent: u8,
    pub danger_percent: u8,
    pub tray_font: String,
    pub tray_font_size: u8,
    pub tray_font_weight: u16,
    /// `COLOR_TEXT_AUTO` (`0xFFFF_FFFF`) = auto contrast, otherwise `0x00RRGGBB`.
    pub color_text: u32,
    pub color_warning: u32,
    pub color_danger: u32,
    pub tray_left_click: TrayClickAction,
    pub tray_middle_click: TrayClickAction,
}

impl Default for AppConfig {
    fn default() -> Self {
        Self {
            start_with_windows: false,
            start_minimized: true,
            confirm_before_clean: false,
            skip_uac: false,
            language: Language::Auto,

            clean_mask: CleanMask::default(),
            auto_clean_enabled: false,
            auto_clean_percent: 80,
            auto_clean_interval_enabled: false,
            auto_clean_interval_min: 30,

            warning_percent: 70,
            danger_percent: 90,
            tray_font: "Segoe UI".to_string(),
            tray_font_size: 11,
            tray_font_weight: 600,
            color_text: COLOR_TEXT_AUTO,
            color_warning: 0x00FF_9500,
            color_danger: 0x00EF_4444,
            tray_left_click: TrayClickAction::ShowFlyout,
            tray_middle_click: TrayClickAction::CleanMemory,
        }
    }
}

pub const MENU_THRESHOLD_PRESETS: [u8; 8] = [50, 60, 70, 75, 80, 85, 90, 95];
pub const MENU_INTERVAL_PRESETS: [u32; 7] = [5, 10, 15, 30, 60, 90, 120];

fn resolve_app_dir(exe_dir: Option<&Path>, appdata: Option<&OsStr>) -> Option<PathBuf> {
    if let Some(dir) = exe_dir {
        if dir.join("portable").exists() || dir.join("config.json").exists() {
            return Some(dir.to_path_buf());
        }
    }
    appdata.map(|dir| PathBuf::from(dir).join("MemPure"))
}

impl AppConfig {
    pub fn app_dir() -> Option<PathBuf> {
        let exe_dir = std::env::current_exe()
            .ok()
            .and_then(|p| p.parent().map(Path::to_path_buf));
        let appdata = std::env::var_os("APPDATA");
        resolve_app_dir(exe_dir.as_deref(), appdata.as_deref())
    }

    pub fn config_path() -> Option<PathBuf> {
        Self::app_dir().map(|dir| dir.join("config.json"))
    }

    pub fn crash_log_path() -> Option<PathBuf> {
        Self::app_dir().map(|dir| dir.join("crash.log"))
    }

    pub fn from_json(input: &str) -> Result<Self, String> {
        let value = parse_json(input)?;
        let entries = value
            .as_object()
            .ok_or_else(|| "config root must be a JSON object".to_string())?;
        let mut cfg = Self::default();
        for (key, val) in entries {
            match key.as_str() {
                "start_with_windows" => {
                    if let Some(b) = val.as_bool() {
                        cfg.start_with_windows = b;
                    }
                }
                "start_minimized" => {
                    if let Some(b) = val.as_bool() {
                        cfg.start_minimized = b;
                    }
                }
                "confirm_before_clean" => {
                    if let Some(b) = val.as_bool() {
                        cfg.confirm_before_clean = b;
                    }
                }
                "skip_uac" => {
                    if let Some(b) = val.as_bool() {
                        cfg.skip_uac = b;
                    }
                }
                "language" => {
                    if let Some(lang) = val.as_str().and_then(Language::from_str) {
                        cfg.language = lang;
                    }
                }
                "clean_mask" => {
                    if let Some(mask_entries) = val.as_object() {
                        for (mk, mv) in mask_entries {
                            let Some(b) = mv.as_bool() else { continue };
                            match mk.as_str() {
                                "working_sets" => cfg.clean_mask.working_sets = b,
                                "system_file_cache" => cfg.clean_mask.system_file_cache = b,
                                "modified_page_list" => cfg.clean_mask.modified_page_list = b,
                                "standby_list" => cfg.clean_mask.standby_list = b,
                                "standby_list_low" => cfg.clean_mask.standby_list_low = b,
                                "modified_file_cache" => cfg.clean_mask.modified_file_cache = b,
                                "registry_cache" => cfg.clean_mask.registry_cache = b,
                                "combine_memory_lists" => cfg.clean_mask.combine_memory_lists = b,
                                _ => {}
                            }
                        }
                    }
                }
                "auto_clean_enabled" => {
                    if let Some(b) = val.as_bool() {
                        cfg.auto_clean_enabled = b;
                    }
                }
                "auto_clean_percent" => {
                    if let Some(n) = val.as_u64() {
                        cfg.auto_clean_percent = n.min(u8::MAX as u64) as u8;
                    }
                }
                "auto_clean_interval_enabled" => {
                    if let Some(b) = val.as_bool() {
                        cfg.auto_clean_interval_enabled = b;
                    }
                }
                "auto_clean_interval_min" => {
                    if let Some(n) = val.as_u64() {
                        cfg.auto_clean_interval_min = n.min(u32::MAX as u64) as u32;
                    }
                }
                "warning_percent" => {
                    if let Some(n) = val.as_u64() {
                        cfg.warning_percent = n.min(u8::MAX as u64) as u8;
                    }
                }
                "danger_percent" => {
                    if let Some(n) = val.as_u64() {
                        cfg.danger_percent = n.min(u8::MAX as u64) as u8;
                    }
                }
                "tray_font" => {
                    if let Some(s) = val.as_str() {
                        cfg.tray_font = s.to_string();
                    }
                }
                "tray_font_size" => {
                    if let Some(n) = val.as_u64() {
                        cfg.tray_font_size = n.min(u8::MAX as u64) as u8;
                    }
                }
                "tray_font_weight" => {
                    if let Some(n) = val.as_u64() {
                        cfg.tray_font_weight = n.min(u16::MAX as u64) as u16;
                    }
                }
                "color_text" => {
                    if let Some(n) = val.as_u64() {
                        cfg.color_text = n.min(u32::MAX as u64) as u32;
                    }
                }
                "color_warning" => {
                    if let Some(n) = val.as_u64() {
                        cfg.color_warning = n.min(u32::MAX as u64) as u32;
                    }
                }
                "color_danger" => {
                    if let Some(n) = val.as_u64() {
                        cfg.color_danger = n.min(u32::MAX as u64) as u32;
                    }
                }
                "tray_left_click" => {
                    if let Some(a) = val.as_str().and_then(TrayClickAction::from_str) {
                        cfg.tray_left_click = a;
                    }
                }
                "tray_middle_click" => {
                    if let Some(a) = val.as_str().and_then(TrayClickAction::from_str) {
                        cfg.tray_middle_click = a;
                    }
                }
                _ => {}
            }
        }
        Ok(cfg)
    }

    pub fn to_json_pretty(&self) -> String {
        let m = &self.clean_mask;
        format!(
            "{{\n  \"start_with_windows\": {},\n  \"start_minimized\": {},\n  \"confirm_before_clean\": {},\n  \"skip_uac\": {},\n  \"language\": \"{}\",\n  \"clean_mask\": {{\n    \"working_sets\": {},\n    \"system_file_cache\": {},\n    \"modified_page_list\": {},\n    \"standby_list\": {},\n    \"standby_list_low\": {},\n    \"modified_file_cache\": {},\n    \"registry_cache\": {},\n    \"combine_memory_lists\": {}\n  }},\n  \"auto_clean_enabled\": {},\n  \"auto_clean_percent\": {},\n  \"auto_clean_interval_enabled\": {},\n  \"auto_clean_interval_min\": {},\n  \"warning_percent\": {},\n  \"danger_percent\": {},\n  \"tray_font\": \"{}\",\n  \"tray_font_size\": {},\n  \"tray_font_weight\": {},\n  \"color_text\": {},\n  \"color_warning\": {},\n  \"color_danger\": {},\n  \"tray_left_click\": \"{}\",\n  \"tray_middle_click\": \"{}\"\n}}",
            self.start_with_windows,
            self.start_minimized,
            self.confirm_before_clean,
            self.skip_uac,
            self.language.as_str(),
            m.working_sets,
            m.system_file_cache,
            m.modified_page_list,
            m.standby_list,
            m.standby_list_low,
            m.modified_file_cache,
            m.registry_cache,
            m.combine_memory_lists,
            self.auto_clean_enabled,
            self.auto_clean_percent,
            self.auto_clean_interval_enabled,
            self.auto_clean_interval_min,
            self.warning_percent,
            self.danger_percent,
            escape_string(&self.tray_font),
            self.tray_font_size,
            self.tray_font_weight,
            self.color_text,
            self.color_warning,
            self.color_danger,
            self.tray_left_click.as_str(),
            self.tray_middle_click.as_str(),
        )
    }

    pub fn load() -> Self {
        let Some(path) = Self::config_path() else {
            return Self::default();
        };
        let Ok(content) = fs::read_to_string(&path) else {
            return Self::default();
        };
        let mut cfg = Self::from_json(&content).unwrap_or_default();
        cfg.sanitize();
        cfg
    }

    pub fn save(&self) -> Result<(), String> {
        let path = Self::config_path().ok_or_else(|| "APPDATA is not set".to_string())?;
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent).map_err(|e| e.to_string())?;
        }
        fs::write(&path, self.to_json_pretty()).map_err(|e| e.to_string())
    }

    pub fn sanitize(&mut self) {
        self.warning_percent = self.warning_percent.clamp(10, 95);
        self.danger_percent = self.danger_percent.clamp(self.warning_percent.min(99), 99);
        self.auto_clean_percent = self.auto_clean_percent.clamp(10, 99);
        self.auto_clean_interval_min = self.auto_clean_interval_min.clamp(1, 1440);
        self.tray_font_size = self.tray_font_size.clamp(6, 20);
        self.tray_font_weight = self.tray_font_weight.clamp(100, 900);
        if self.tray_font.trim().is_empty() {
            self.tray_font = "Segoe UI".to_string();
        }
        if self.color_text != COLOR_TEXT_AUTO {
            self.color_text &= 0x00FF_FFFF;
        }
        self.color_warning &= 0x00FF_FFFF;
        self.color_danger &= 0x00FF_FFFF;
    }

    pub fn effective_auto_clean_mask(&self) -> CleanMask {
        self.clean_mask.clone()
    }

    pub fn sync_skip_uac_task(&self, is_elevated: bool) -> Result<(), String> {
        if !is_elevated {
            return Err("Administrator privileges required for Skip UAC task".to_string());
        }
        if self.skip_uac {
            let exe = std::env::current_exe().map_err(|e| e.to_string())?;
            let tr = format!("\"{}\"", exe.display());
            let mut cmd = Command::new("schtasks");
            cmd.creation_flags(CREATE_NO_WINDOW).args([
                "/Create",
                "/TN",
                SKIP_UAC_TASK_NAME,
                "/TR",
                &tr,
                "/SC",
                "ONLOGON",
                "/RL",
                "HIGHEST",
                "/F",
            ]);
            let status = cmd.status().map_err(|e| e.to_string())?;
            if status.success() {
                Ok(())
            } else {
                Err(format!("schtasks /Create failed: {status}"))
            }
        } else {
            let mut cmd = Command::new("schtasks");
            cmd.creation_flags(CREATE_NO_WINDOW)
                .args(["/Delete", "/TN", SKIP_UAC_TASK_NAME, "/F"]);
            let _ = cmd.status();
            Ok(())
        }
    }

    pub fn sync_autostart(&self, is_elevated: bool) -> Result<(), String> {
        const RUN_SUBKEY: PCWSTR = w!("Software\\Microsoft\\Windows\\CurrentVersion\\Run");
        const VALUE_NAME: PCWSTR = w!("MemPure");

        if self.skip_uac && self.start_with_windows && is_elevated {
            let _ = self.sync_skip_uac_task(true);
            unsafe {
                let mut key = HKEY::default();
                if RegOpenKeyExW(HKEY_CURRENT_USER, RUN_SUBKEY, 0, KEY_SET_VALUE, &mut key).is_ok()
                {
                    let _ = RegDeleteValueW(key, VALUE_NAME);
                    let _ = RegCloseKey(key);
                }
            }
            return Ok(());
        }

        unsafe {
            let mut key = HKEY::default();
            let open_status =
                RegOpenKeyExW(HKEY_CURRENT_USER, RUN_SUBKEY, 0, KEY_SET_VALUE, &mut key);
            if open_status.is_err() {
                return Err(format!("Failed to open Run key: {:?}", open_status));
            }

            let res = if self.start_with_windows {
                match std::env::current_exe() {
                    Ok(exe) => {
                        let cmd = format!("\"{}\"", exe.display());
                        let wide: Vec<u16> = cmd.encode_utf16().chain(std::iter::once(0)).collect();
                        let bytes = std::slice::from_raw_parts(
                            wide.as_ptr() as *const u8,
                            wide.len() * std::mem::size_of::<u16>(),
                        );
                        let st = RegSetValueExW(key, VALUE_NAME, 0, REG_SZ, Some(bytes));
                        if st.is_err() {
                            Err(format!("Failed to write Run value: {:?}", st))
                        } else {
                            Ok(())
                        }
                    }
                    Err(e) => Err(e.to_string()),
                }
            } else {
                let _ = RegDeleteValueW(key, VALUE_NAME);
                Ok(())
            };

            let _ = RegCloseKey(key);
            res
        }
    }

    pub fn append_crash_log(kind: &str, details: &str) {
        if let Some(path) = Self::crash_log_path() {
            append_crash_log_to_path(&path, kind, details);
        }
    }

    pub fn install_crash_logger() {
        std::panic::set_hook(Box::new(|info| {
            let thread = std::thread::current();
            let thread_name = thread.name().unwrap_or("unnamed");
            let location = info
                .location()
                .map(|loc| format!("{}:{}:{}", loc.file(), loc.line(), loc.column()))
                .unwrap_or_else(|| "unknown".to_string());
            let payload = if let Some(s) = info.payload().downcast_ref::<&str>() {
                *s
            } else if let Some(s) = info.payload().downcast_ref::<String>() {
                s.as_str()
            } else {
                "<non-string panic>"
            };
            let msg = format!("thread={thread_name} location={location} message={payload}");
            AppConfig::append_crash_log("PANIC", &msg);
        }));

        unsafe {
            let _ = SetUnhandledExceptionFilter(Some(unhandled_exception_filter));
        }
    }
}

fn append_crash_log_to_path(path: &Path, kind: &str, details: &str) {
    if let Some(parent) = path.parent() {
        let _ = fs::create_dir_all(parent);
    }
    let truncate = fs::metadata(path)
        .map(|m| m.len() > CRASH_LOG_MAX_BYTES)
        .unwrap_or(false);
    let st = unsafe { GetLocalTime() };
    let sanitized = details.replace('\r', " ").replace('\n', " ");
    let line = format!(
        "{:04}-{:02}-{:02} {:02}:{:02}:{:02} [v{}] [{}] {}\r\n",
        st.wYear,
        st.wMonth,
        st.wDay,
        st.wHour,
        st.wMinute,
        st.wSecond,
        env!("CARGO_PKG_VERSION"),
        kind,
        sanitized,
    );
    let mut opts = OpenOptions::new();
    opts.create(true).write(true);
    if truncate {
        opts.truncate(true);
    } else {
        opts.append(true);
    }
    if let Ok(mut file) = opts.open(path) {
        let _ = file.write_all(line.as_bytes());
    }
}

unsafe extern "system" fn unhandled_exception_filter(info: *const EXCEPTION_POINTERS) -> i32 {
    const EXCEPTION_CONTINUE_SEARCH: i32 = 0;
    let details = if !info.is_null() && !(*info).ExceptionRecord.is_null() {
        let rec = &*(*info).ExceptionRecord;
        format!(
            "code=0x{:08X} addr=0x{:X} flags=0x{:08X}",
            rec.ExceptionCode.0 as u32,
            rec.ExceptionAddress as usize,
            rec.ExceptionFlags
        )
    } else {
        "unhandled native exception (no exception record)".to_string()
    };
    AppConfig::append_crash_log("SEH", &details);
    EXCEPTION_CONTINUE_SEARCH
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn clean_mask_defaults_match_memreduct_safe_profile() {
        let mask = CleanMask::default();
        assert!(mask.working_sets);
        assert!(mask.system_file_cache);
        assert!(!mask.modified_page_list);
        assert!(!mask.standby_list);
        assert!(mask.standby_list_low);
        assert!(mask.modified_file_cache);
        assert!(mask.registry_cache);
        assert!(mask.combine_memory_lists);
        assert!(mask.any_enabled());
    }

    #[test]
    fn auto_clean_mask_honors_selected_standby_and_modified_regions() {
        let mut cfg = AppConfig::default();
        assert!(!cfg.clean_mask.standby_list);
        assert!(!cfg.clean_mask.modified_page_list);

        cfg.clean_mask.standby_list = true;
        cfg.clean_mask.modified_page_list = true;
        let eff = cfg.effective_auto_clean_mask();
        assert!(eff.standby_list);
        assert!(eff.modified_page_list);
    }

    #[test]
    fn config_json_roundtrip() {
        let mut cfg = AppConfig::default();
        cfg.auto_clean_enabled = true;
        cfg.auto_clean_percent = 85;
        cfg.auto_clean_interval_enabled = true;
        cfg.auto_clean_interval_min = 45;
        cfg.language = Language::ZhCn;
        cfg.tray_left_click = TrayClickAction::CleanMemory;
        cfg.color_text = 0x0011_2233;

        let json = cfg.to_json_pretty();
        let decoded = AppConfig::from_json(&json).expect("deserialize");
        assert_eq!(cfg, decoded);
    }

    #[test]
    fn config_ignores_removed_legacy_keys() {
        let legacy = r#"{
            "always_on_top": false,
            "hotkey_enabled": true,
            "hotkey_preset": "ctrl_f1",
            "tray_style": "ring",
            "tray_transparent_bg": false,
            "tray_show_border": true,
            "tray_rounded": false,
            "tray_antialias": false,
            "color_bg_normal": 12345,
            "allow_standby_on_autoclean": false,
            "log_clean_results": true,
            "show_clean_balloon": true,
            "balloon_sound": true,
            "warning_percent": 65
        }"#;
        let decoded = AppConfig::from_json(legacy).expect("legacy json loads");
        assert_eq!(decoded.warning_percent, 65);
        assert_eq!(decoded.danger_percent, 90);
    }

    #[test]
    fn crash_log_writes_structured_entry() {
        let path = std::env::temp_dir().join(format!(
            "mempure_crash_log_test_{}.log",
            std::process::id()
        ));
        let _ = fs::remove_file(&path);
        append_crash_log_to_path(&path, "PANIC", "test panic payload");
        let content = fs::read_to_string(&path).expect("read crash log");
        let _ = fs::remove_file(&path);
        let version_tag = format!("[v{}]", env!("CARGO_PKG_VERSION"));
        assert!(content.contains(&version_tag), "missing version tag: {content}");
        assert!(content.contains("[PANIC]"), "missing kind tag: {content}");
        assert!(
            content.contains("test panic payload"),
            "missing details: {content}"
        );
    }

    #[test]
    fn sanitize_clamps_thresholds_and_font() {
        let mut cfg = AppConfig::default();
        cfg.warning_percent = 99;
        cfg.danger_percent = 50;
        cfg.tray_font_size = 2;
        cfg.tray_font = "   ".to_string();
        cfg.sanitize();
        assert_eq!(cfg.warning_percent, 95);
        assert_eq!(cfg.danger_percent, 95);
        assert_eq!(cfg.tray_font_size, 6);
        assert_eq!(cfg.tray_font, "Segoe UI");
    }

    #[test]
    fn portable_mode_prefers_exe_dir_when_marker_present() {
        let base = std::env::temp_dir().join(format!(
            "mempure_portable_test_{}",
            std::process::id()
        ));
        let exe_dir = base.join("exe");
        let appdata_dir = base.join("appdata");
        let _ = fs::remove_dir_all(&base);
        fs::create_dir_all(&exe_dir).expect("create exe temp dir");
        fs::create_dir_all(&appdata_dir).expect("create appdata temp dir");

        let resolved_default = resolve_app_dir(Some(&exe_dir), Some(appdata_dir.as_os_str()));
        assert_eq!(resolved_default, Some(appdata_dir.join("MemPure")));

        fs::write(exe_dir.join("portable"), "").expect("create portable marker");
        let resolved_portable = resolve_app_dir(Some(&exe_dir), Some(appdata_dir.as_os_str()));
        assert_eq!(resolved_portable, Some(exe_dir.clone()));

        let _ = fs::remove_dir_all(&base);
    }
}
