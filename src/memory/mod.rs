pub mod cleaner;

use std::ffi::c_void;
use std::mem::size_of;
use windows::core::{s, w};
use windows::Win32::System::LibraryLoader::{GetModuleHandleW, GetProcAddress};
use windows::Win32::System::ProcessStatus::{GetPerformanceInfo, PERFORMANCE_INFORMATION};
use windows::Win32::System::SystemInformation::{GlobalMemoryStatusEx, MEMORYSTATUSEX};

pub(crate) const SYSTEM_FILE_CACHE_INFORMATION: u32 = 21;

#[repr(C)]
#[derive(Default)]
pub(crate) struct SystemFileCacheInformation {
    pub current_size: usize,
    pub peak_size: usize,
    pub page_fault_count: u32,
    pub minimum_working_set: usize,
    pub maximum_working_set: usize,
    pub current_size_including_transition_in_pages: usize,
    pub peak_size_including_transition_in_pages: usize,
    pub transition_repurpose_count: u32,
    pub flags: u32,
}

type NtQuerySystemInformationFn = unsafe extern "system" fn(
    system_information_class: u32,
    system_information: *mut c_void,
    system_information_length: u32,
    return_length: *mut u32,
) -> i32;

fn query_system_file_cache_bytes() -> Option<u64> {
    unsafe {
        let ntdll = GetModuleHandleW(w!("ntdll.dll")).ok()?;
        let proc_addr = GetProcAddress(ntdll, s!("NtQuerySystemInformation"))?;
        let func: NtQuerySystemInformationFn = std::mem::transmute(proc_addr);
        let mut info = SystemFileCacheInformation::default();
        let mut ret_len = 0u32;
        let status = func(
            SYSTEM_FILE_CACHE_INFORMATION,
            &mut info as *mut _ as *mut c_void,
            size_of::<SystemFileCacheInformation>() as u32,
            &mut ret_len,
        );
        if status >= 0 {
            Some(info.current_size as u64)
        } else {
            None
        }
    }
}

#[derive(Debug, Clone, Copy, Default)]
pub struct MemoryStats {
    pub total_phys: u64,
    pub avail_phys: u64,
    pub used_phys: u64,
    pub load_percent: u8,
    pub load_percent_f: f64,
    pub total_pagefile: u64,
    pub avail_pagefile: u64,
    pub used_pagefile: u64,
    pub commit_percent: u8,
    pub commit_percent_f: f64,
    pub system_cache_bytes: u64,
    pub system_ws_bytes: u64,
    pub system_ws_percent_f: f64,
    pub commit_total_bytes: u64,
    pub commit_limit_bytes: u64,
    pub kernel_paged_bytes: u64,
    pub kernel_nonpaged_bytes: u64,
    pub process_count: u32,
}

impl MemoryStats {
    pub fn query() -> Result<Self, String> {
        let mut status = MEMORYSTATUSEX {
            dwLength: size_of::<MEMORYSTATUSEX>() as u32,
            ..Default::default()
        };
        unsafe {
            GlobalMemoryStatusEx(&mut status)
                .map_err(|e| format!("GlobalMemoryStatusEx failed: {e}"))?;
        }

        let used_phys = status.ullTotalPhys.saturating_sub(status.ullAvailPhys);
        let load_percent_f = if status.ullTotalPhys > 0 {
            ((used_phys as f64 / status.ullTotalPhys as f64) * 100.0).clamp(0.0, 100.0)
        } else {
            status.dwMemoryLoad as f64
        };
        let used_pagefile = status.ullTotalPageFile.saturating_sub(status.ullAvailPageFile);
        let mut commit_percent_f = if status.ullTotalPageFile > 0 {
            ((used_pagefile as f64 / status.ullTotalPageFile as f64) * 100.0).clamp(0.0, 100.0)
        } else {
            0.0
        };

        let mut perf = PERFORMANCE_INFORMATION {
            cb: size_of::<PERFORMANCE_INFORMATION>() as u32,
            ..Default::default()
        };
        let (
            system_cache_bytes,
            commit_total_bytes,
            commit_limit_bytes,
            kernel_paged_bytes,
            kernel_nonpaged_bytes,
            process_count,
        ) = unsafe {
            if GetPerformanceInfo(&mut perf, size_of::<PERFORMANCE_INFORMATION>() as u32).is_ok() {
                let page_size = perf.PageSize as u64;
                let commit_total = perf.CommitTotal as u64 * page_size;
                let commit_limit = perf.CommitLimit as u64 * page_size;
                if commit_limit > 0 {
                    commit_percent_f =
                        ((commit_total as f64 / commit_limit as f64) * 100.0).clamp(0.0, 100.0);
                }
                (
                    perf.SystemCache as u64 * page_size,
                    commit_total,
                    commit_limit,
                    perf.KernelPaged as u64 * page_size,
                    perf.KernelNonpaged as u64 * page_size,
                    perf.ProcessCount,
                )
            } else {
                (0, used_pagefile, status.ullTotalPageFile, 0, 0, 0)
            }
        };

        let system_ws_bytes = query_system_file_cache_bytes().unwrap_or(system_cache_bytes);
        let system_ws_percent_f = if status.ullTotalPhys > 0 {
            ((system_ws_bytes as f64 / status.ullTotalPhys as f64) * 100.0).clamp(0.0, 100.0)
        } else {
            0.0
        };

        Ok(Self {
            total_phys: status.ullTotalPhys,
            avail_phys: status.ullAvailPhys,
            used_phys,
            load_percent: status.dwMemoryLoad.min(100) as u8,
            load_percent_f,
            total_pagefile: status.ullTotalPageFile,
            avail_pagefile: status.ullAvailPageFile,
            used_pagefile,
            commit_percent: commit_percent_f.round().clamp(0.0, 100.0) as u8,
            commit_percent_f,
            system_cache_bytes,
            system_ws_bytes,
            system_ws_percent_f,
            commit_total_bytes,
            commit_limit_bytes,
            kernel_paged_bytes,
            kernel_nonpaged_bytes,
            process_count,
        })
    }

    pub fn to_json_pretty(&self) -> String {
        format!(
            "{{\n  \"total_phys\": {},\n  \"avail_phys\": {},\n  \"used_phys\": {},\n  \"load_percent\": {},\n  \"load_percent_f\": {},\n  \"total_pagefile\": {},\n  \"avail_pagefile\": {},\n  \"used_pagefile\": {},\n  \"commit_percent\": {},\n  \"commit_percent_f\": {},\n  \"system_cache_bytes\": {},\n  \"system_ws_bytes\": {},\n  \"system_ws_percent_f\": {},\n  \"commit_total_bytes\": {},\n  \"commit_limit_bytes\": {},\n  \"kernel_paged_bytes\": {},\n  \"kernel_nonpaged_bytes\": {},\n  \"process_count\": {}\n}}",
            self.total_phys,
            self.avail_phys,
            self.used_phys,
            self.load_percent,
            self.load_percent_f,
            self.total_pagefile,
            self.avail_pagefile,
            self.used_pagefile,
            self.commit_percent,
            self.commit_percent_f,
            self.system_cache_bytes,
            self.system_ws_bytes,
            self.system_ws_percent_f,
            self.commit_total_bytes,
            self.commit_limit_bytes,
            self.kernel_paged_bytes,
            self.kernel_nonpaged_bytes,
            self.process_count,
        )
    }
}

pub fn format_bytes(bytes: u64) -> String {
    const KB: f64 = 1024.0;
    const MB: f64 = KB * 1024.0;
    const GB: f64 = MB * 1024.0;
    let b = bytes as f64;
    if b >= GB {
        format!("{:.2} GB", b / GB)
    } else if b >= MB {
        format!("{:.0} MB", b / MB)
    } else if b >= KB {
        format!("{:.0} KB", b / KB)
    } else {
        format!("{bytes} B")
    }
}

pub fn format_gb_short(bytes: u64) -> String {
    const GB: f64 = 1024.0 * 1024.0 * 1024.0;
    format!("{:.1} GB", bytes as f64 / GB)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn query_memory_stats_is_sane() {
        let stats = MemoryStats::query().expect("MemoryStats::query should succeed");
        assert!(stats.total_phys > 0);
        assert!(stats.used_phys <= stats.total_phys);
        assert!(stats.load_percent <= 100);
        assert!((0.0..=100.0).contains(&stats.load_percent_f));
        assert!(stats.commit_percent <= 100);
        assert!((0.0..=100.0).contains(&stats.commit_percent_f));
        assert!((0.0..=100.0).contains(&stats.system_ws_percent_f));
        assert!(stats.process_count > 0);
    }

    #[test]
    fn byte_formatting() {
        assert_eq!(format_bytes(512), "512 B");
        assert_eq!(format_bytes(2048), "2 KB");
        assert_eq!(format_bytes(5 * 1024 * 1024), "5 MB");
        assert_eq!(format_bytes(2 * 1024 * 1024 * 1024), "2.00 GB");
        assert_eq!(format_gb_short(16 * 1024 * 1024 * 1024), "16.0 GB");
    }
}
