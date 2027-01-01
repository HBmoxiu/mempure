#![cfg_attr(not(test), windows_subsystem = "windows")]

mod config;
mod i18n;
mod json;
mod memory;
mod render;
mod ui;

use crate::config::AppConfig;
use crate::memory::cleaner::clean_memory;
use crate::memory::{format_bytes, MemoryStats};
use crate::ui::app::RunOptions;
use windows::Win32::System::Console::{AttachConsole, ATTACH_PARENT_PROCESS};

fn attach_parent_console_if_available() {
    unsafe {
        let _ = AttachConsole(ATTACH_PARENT_PROCESS);
    }
}

fn main() {
    AppConfig::install_crash_logger();
    let args: Vec<String> = std::env::args().skip(1).collect();

    if args.iter().any(|a| a == "--version" || a == "-V") {
        attach_parent_console_if_available();
        println!("mempure {}", env!("CARGO_PKG_VERSION"));
        return;
    }

    if args.iter().any(|a| a == "--stats") {
        attach_parent_console_if_available();
        match MemoryStats::query() {
            Ok(stats) => {
                println!("{}", stats.to_json_pretty());
            }
            Err(e) => {
                eprintln!("Error querying memory stats: {e}");
                std::process::exit(1);
            }
        }
        return;
    }

    if args.iter().any(|a| a == "--clean") {
        attach_parent_console_if_available();
        let cfg = AppConfig::load();
        let res = clean_memory(&cfg.clean_mask);
        if res.requires_admin {
            eprintln!("Administrator privileges are required to clean system memory lists.");
            std::process::exit(2);
        }
        println!(
            "Freed {} ({} -> {}) in {} ms ({}/{} operations succeeded)",
            format_bytes(res.freed_bytes),
            format_bytes(res.before_used),
            format_bytes(res.after_used),
            res.elapsed_ms,
            res.operations_succeeded,
            res.operations_attempted
        );
        return;
    }

    let set_skip_uac_on_start = if args.iter().any(|a| a == "--enable-skip-uac") {
        Some(true)
    } else if args.iter().any(|a| a == "--disable-skip-uac") {
        Some(false)
    } else {
        None
    };

    let options = RunOptions {
        open_on_start: args.iter().any(|a| a == "--open" || a == "--clean-and-open"),
        open_settings_on_start: args.iter().any(|a| a == "--open-settings")
            || set_skip_uac_on_start.is_some(),
        clean_on_start: args.iter().any(|a| a == "--clean-and-open"),
        set_skip_uac_on_start,
        from_skip_uac: args.iter().any(|a| a == "--from-skip-uac"),
    };

    if let Err(e) = ui::app::run(options) {
        AppConfig::append_crash_log("FATAL", &e);
        attach_parent_console_if_available();
        eprintln!("MemPure fatal error: {e}");
        std::process::exit(1);
    }
}
