use crate::config::CleanMask;
use crate::memory::{MemoryStats, SystemFileCacheInformation, SYSTEM_FILE_CACHE_INFORMATION};
use std::ffi::c_void;
use std::mem::size_of;
use std::ptr::null_mut;
use std::time::Instant;
use windows::core::{s, w, PCWSTR};
use windows::Win32::Foundation::{CloseHandle, GetLastError, ERROR_NOT_ALL_ASSIGNED, HANDLE, LUID};
use windows::Win32::Security::{
    AdjustTokenPrivileges, GetTokenInformation, LookupPrivilegeValueW, TokenElevation,
    SE_PRIVILEGE_ENABLED, TOKEN_ADJUST_PRIVILEGES, TOKEN_ELEVATION, TOKEN_PRIVILEGES, TOKEN_QUERY,
};
use windows::Win32::Storage::FileSystem::{
    CreateFileW, FlushFileBuffers, GetDriveTypeW, GetLogicalDriveStringsW,
    FILE_FLAGS_AND_ATTRIBUTES, FILE_GENERIC_WRITE, FILE_SHARE_READ, FILE_SHARE_WRITE,
    OPEN_EXISTING,
};
use windows::Win32::System::LibraryLoader::{GetModuleHandleW, GetProcAddress};
use windows::Win32::System::Threading::{GetCurrentProcess, OpenProcessToken};
use windows::Win32::UI::Shell::ShellExecuteW;
use windows::Win32::UI::WindowsAndMessaging::{AllowSetForegroundWindow, ASFW_ANY, SW_SHOWNORMAL};

const SYSTEM_MEMORY_LIST_INFORMATION: u32 = 80;
const SYSTEM_COMBINE_PHYSICAL_MEMORY_INFORMATION: u32 = 130;
const SYSTEM_REGISTRY_RECONCILIATION_INFORMATION: u32 = 155;

const MEMORY_EMPTY_WORKING_SETS: i32 = 2;
const MEMORY_FLUSH_MODIFIED_LIST: i32 = 3;
const MEMORY_PURGE_STANDBY_LIST: i32 = 4;
const MEMORY_PURGE_LOW_PRIORITY_STANDBY_LIST: i32 = 5;

const DRIVE_FIXED: u32 = 3;

#[repr(C)]
#[derive(Default)]
struct MemoryCombineInformationEx {
    handle: usize,
    pages_combined: usize,
    flags: u32,
}

type NtSetSystemInformationFn = unsafe extern "system" fn(
    system_information_class: u32,
    system_information: *mut c_void,
    system_information_length: u32,
) -> i32;

#[derive(Debug, Clone, Copy, Default)]
pub struct CleanResult {
    pub before_used: u64,
    pub after_used: u64,
    pub freed_bytes: u64,
    pub elapsed_ms: u64,
    pub operations_attempted: u32,
    pub operations_succeeded: u32,
    pub requires_admin: bool,
}

pub fn is_elevated() -> bool {
    unsafe {
        let mut token = HANDLE::default();
        if OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &mut token).is_err() {
            return false;
        }
        let mut elevation = TOKEN_ELEVATION::default();
        let mut ret_len = 0u32;
        let ok = GetTokenInformation(
            token,
            TokenElevation,
            Some(&mut elevation as *mut _ as *mut c_void),
            size_of::<TOKEN_ELEVATION>() as u32,
            &mut ret_len,
        )
        .is_ok();
        let _ = CloseHandle(token);
        ok && elevation.TokenIsElevated != 0
    }
}

pub fn relaunch_elevated(args: &str) -> Result<(), String> {
    let exe = std::env::current_exe().map_err(|e| e.to_string())?;
    let exe_w: Vec<u16> = exe
        .as_os_str()
        .to_string_lossy()
        .encode_utf16()
        .chain(std::iter::once(0))
        .collect();
    let args_w: Vec<u16> = args.encode_utf16().chain(std::iter::once(0)).collect();
    let verb = w!("runas");

    let res = unsafe {
        let _ = AllowSetForegroundWindow(ASFW_ANY);
        ShellExecuteW(
            None,
            verb,
            PCWSTR(exe_w.as_ptr()),
            if args.is_empty() {
                PCWSTR::null()
            } else {
                PCWSTR(args_w.as_ptr())
            },
            PCWSTR::null(),
            SW_SHOWNORMAL,
        )
    };
    if res.0 as isize <= 32 {
        Err(format!("ShellExecuteW(runas) failed with code {}", res.0 as isize))
    } else {
        Ok(())
    }
}

fn enable_privilege(name: PCWSTR) -> bool {
    unsafe {
        let mut token = HANDLE::default();
        if OpenProcessToken(
            GetCurrentProcess(),
            TOKEN_ADJUST_PRIVILEGES | TOKEN_QUERY,
            &mut token,
        )
        .is_err()
        {
            return false;
        }

        let mut luid = LUID::default();
        let ok = if LookupPrivilegeValueW(None, name, &mut luid).is_ok() {
            let mut tp = TOKEN_PRIVILEGES {
                PrivilegeCount: 1,
                ..Default::default()
            };
            tp.Privileges[0].Luid = luid;
            tp.Privileges[0].Attributes = SE_PRIVILEGE_ENABLED;
            AdjustTokenPrivileges(token, false, Some(&tp), 0, None, None).is_ok()
                && GetLastError() != ERROR_NOT_ALL_ASSIGNED
        } else {
            false
        };

        let _ = CloseHandle(token);
        ok
    }
}

fn resolve_nt_set_system_information() -> Option<NtSetSystemInformationFn> {
    unsafe {
        let ntdll = GetModuleHandleW(w!("ntdll.dll")).ok()?;
        let proc_addr = GetProcAddress(ntdll, s!("NtSetSystemInformation"))?;
        Some(std::mem::transmute::<_, NtSetSystemInformationFn>(proc_addr))
    }
}

fn flush_modified_file_cache() -> bool {
    let mut buf = [0u16; 256];
    let len = unsafe { GetLogicalDriveStringsW(Some(&mut buf)) } as usize;
    if len == 0 || len >= buf.len() {
        return false;
    }

    let mut flushed_any = false;
    let slice = &buf[..len];
    let mut start = 0;
    while start < slice.len() {
        let Some(rel_end) = slice[start..].iter().position(|&c| c == 0) else {
            break;
        };
        if rel_end == 0 {
            break;
        }
        let drive = &slice[start..start + rel_end];
        let dtype = unsafe { GetDriveTypeW(PCWSTR(drive.as_ptr())) };
        if dtype == DRIVE_FIXED && !drive.is_empty() {
            let letter = drive[0];
            // Device path: \\.\X:\0
            let vol_path: [u16; 7] = [
                b'\\' as u16,
                b'\\' as u16,
                b'.' as u16,
                b'\\' as u16,
                letter,
                b':' as u16,
                0,
            ];
            unsafe {
                if let Ok(handle) = CreateFileW(
                    PCWSTR(vol_path.as_ptr()),
                    FILE_GENERIC_WRITE.0,
                    FILE_SHARE_READ | FILE_SHARE_WRITE,
                    None,
                    OPEN_EXISTING,
                    FILE_FLAGS_AND_ATTRIBUTES(0),
                    None,
                ) {
                    if FlushFileBuffers(handle).is_ok() {
                        flushed_any = true;
                    }
                    let _ = CloseHandle(handle);
                }
            }
        }
        start += rel_end + 1;
    }
    flushed_any
}

pub fn clean_memory(mask: &CleanMask) -> CleanResult {
    let start = Instant::now();
    let before_used = MemoryStats::query().map(|s| s.used_phys).unwrap_or(0);

    if !mask.any_enabled() {
        return CleanResult {
            before_used,
            after_used: before_used,
            ..Default::default()
        };
    }

    if !is_elevated() {
        return CleanResult {
            before_used,
            after_used: before_used,
            requires_admin: true,
            ..Default::default()
        };
    }

    let Some(nt_set_sys_info) = resolve_nt_set_system_information() else {
        return CleanResult {
            before_used,
            after_used: before_used,
            ..Default::default()
        };
    };

    let _ = enable_privilege(w!("SeProfileSingleProcessPrivilege"));
    let _ = enable_privilege(w!("SeIncreaseQuotaPrivilege"));

    let mut attempted = 0u32;
    let mut succeeded = 0u32;

    let run_mem_list_cmd = |mut cmd: i32| -> bool {
        let status = unsafe {
            nt_set_sys_info(
                SYSTEM_MEMORY_LIST_INFORMATION,
                &mut cmd as *mut _ as *mut c_void,
                size_of::<i32>() as u32,
            )
        };
        status >= 0
    };

    if mask.working_sets {
        attempted += 1;
        if run_mem_list_cmd(MEMORY_EMPTY_WORKING_SETS) {
            succeeded += 1;
        }
    }

    if mask.system_file_cache {
        attempted += 1;
        let mut cache_info = SystemFileCacheInformation {
            minimum_working_set: usize::MAX,
            maximum_working_set: usize::MAX,
            ..Default::default()
        };
        let status = unsafe {
            nt_set_sys_info(
                SYSTEM_FILE_CACHE_INFORMATION,
                &mut cache_info as *mut _ as *mut c_void,
                size_of::<SystemFileCacheInformation>() as u32,
            )
        };
        if status >= 0 {
            succeeded += 1;
        }
    }

    if mask.modified_page_list {
        attempted += 1;
        if run_mem_list_cmd(MEMORY_FLUSH_MODIFIED_LIST) {
            succeeded += 1;
        }
    }

    if mask.standby_list {
        attempted += 1;
        if run_mem_list_cmd(MEMORY_PURGE_STANDBY_LIST) {
            succeeded += 1;
        }
    }

    if mask.standby_list_low {
        attempted += 1;
        if run_mem_list_cmd(MEMORY_PURGE_LOW_PRIORITY_STANDBY_LIST) {
            succeeded += 1;
        }
    }

    if mask.modified_file_cache {
        attempted += 1;
        if flush_modified_file_cache() {
            succeeded += 1;
        }
    }

    if mask.registry_cache {
        attempted += 1;
        let status = unsafe {
            nt_set_sys_info(SYSTEM_REGISTRY_RECONCILIATION_INFORMATION, null_mut(), 0)
        };
        if status >= 0 {
            succeeded += 1;
        }
    }

    if mask.combine_memory_lists {
        attempted += 1;
        let mut combine = MemoryCombineInformationEx::default();
        let status = unsafe {
            nt_set_sys_info(
                SYSTEM_COMBINE_PHYSICAL_MEMORY_INFORMATION,
                &mut combine as *mut _ as *mut c_void,
                size_of::<MemoryCombineInformationEx>() as u32,
            )
        };
        if status >= 0 {
            succeeded += 1;
        }
    }

    let after_used = MemoryStats::query().map(|s| s.used_phys).unwrap_or(before_used);
    let freed_bytes = before_used.saturating_sub(after_used);

    CleanResult {
        before_used,
        after_used,
        freed_bytes,
        elapsed_ms: start.elapsed().as_millis() as u64,
        operations_attempted: attempted,
        operations_succeeded: succeeded,
        requires_admin: false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn struct_layouts_match_windows_abi() {
        #[cfg(target_pointer_width = "64")]
        {
            assert_eq!(size_of::<SystemFileCacheInformation>(), 64);
            assert_eq!(size_of::<MemoryCombineInformationEx>(), 24);
        }
    }

    #[test]
    fn ntdll_resolver_finds_nt_set_system_information() {
        assert!(resolve_nt_set_system_information().is_some());
    }
}
