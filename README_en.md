# MemPure

<p align="center">
  <strong>Ultra-lightweight native Windows 11 memory monitor &amp; optimizer written in Rust.</strong>
</p>

<p align="center">
  <img alt="Rust" src="https://img.shields.io/badge/Rust-2021-orange?logo=rust">
  <img alt="Platform" src="https://img.shields.io/badge/Platform-Windows%2010%2F11-0078D4?logo=windows">
  <img alt="License" src="https://img.shields.io/badge/License-MIT-green">
  <img alt="Direct2D" src="https://img.shields.io/badge/Render-Direct2D%20%2B%20DirectWrite-512BD4">
</p>

<p align="center">
  <a href="README.md">简体中文</a> | <strong>English</strong>
</p>

---

**MemPure** is a modern, ultra-lightweight alternative to classic Windows memory cleaners like Mem Reduct. It keeps the tiny footprint of a native Win32 utility while replacing blurry/jagged GDI tray text with **Direct2D + DirectWrite grayscale anti-aliased rendering** and a **Windows 11 Acrylic flyout panel**.

## Download

Get the latest release from the [Releases page](https://github.com/HBmoxiu/mempure/releases):

- **Installer (`MemPure-v*-x64-setup.exe`)** — Per-user Inno Setup installer by default with optional desktop shortcut & autostart; removes autostart and the Skip-UAC task on uninstall. Stores config in `%APPDATA%\MemPure`.
- **Portable (`MemPure-v*-x64-portable.zip` / `.7z`)** — Ready to run with a bundled `portable` marker file; stores `config.json` and `crash.log` alongside `mempure.exe`.
- **Checksums (`SHA256SUMS.txt`)** — SHA-256 digests for all release assets.

## Highlights

- **Native Windows 11 Tray Icon (Zero Jaggedness)** — Rendered dynamically via WIC + Direct2D + DirectWrite (`D2D1_TEXT_ANTIALIAS_MODE_GRAYSCALE`) at exact `GetSystemMetricsForDpi(SM_CXSMICON, dpi)` resolution for clean edges at 100%, 125%, 150%, and 200% scaling. Clean transparent digits normally; rounded amber/red alert pill only when reaching your warning/danger threshold.
- **Windows 11 Native Acrylic Flyout** — Compact `420 × 336` DIP transient flyout using `DWMWA_SYSTEMBACKDROP_TYPE` (`DWMSBT_TRANSIENTWINDOW`), rounded corners, and automatic dark/light theme adaptation. Falls back gracefully on Windows 10.
- **Full Native Memory Cleaning (8 Regions)** — Uses `ntdll.dll!NtSetSystemInformation` and volume flushing to clean:
  - Working Sets (`MemoryEmptyWorkingSets`)
  - System File Cache (`SystemFileCacheInformation`)
  - Modified Page List (`MemoryFlushModifiedList`)
  - Standby List (`MemoryPurgeStandbyList`)
  - Low-Priority Standby List (`MemoryPurgeLowPriorityStandbyList`)
  - Modified File Cache (`FlushFileBuffers` on fixed volumes)
  - Registry Cache (`SystemRegistryReconciliationInformation`, Win8.1+)
  - Combine Memory Lists (`SystemCombinePhysicalMemoryInformation`)
- **Unified Win11 Acrylic Flyout with Embedded 3-Tab Settings** — Compact `420 × 336` DIP Overview panel that smoothly glides vertically to `420 × 480` DIP for the embedded Settings panel:
  - **General**: Autostart, Start Minimized, Confirm Clean, Skip UAC Task, Language dropdown;
  - **Memory Cleaning**: 8 native regions (aggressive ones at the bottom, off by default with warning prompt), auto threshold & interval with direct keyboard entry + `−/+` steppers;
  - **Tray Icon**: Warning/danger thresholds & alert pill colors, auto/custom text color, native font picker, left/middle click actions.
- **Dark-Mode Context Menu & Multi-Line Tooltip** — Follows Windows dark/light theme via `uxtheme.dll`, anchors safely above the taskbar even right after pressing the Win key, and shows a crisp 3-line hover tooltip (Physical / Virtual / System WS).
- **Zero Bloat & Safe by Design** — Zero external crates beyond `windows` (built-in minimal JSON parser, no `serde`/`serde_json`), embedded multi-resolution outlined `"67"` `.ico` & `VERSIONINFO`, cached DirectWrite `IDWriteTextFormat`, software Direct2D flyout (no ~100 MB GPU driver load), automatic `Drop` cleanup for COM/GDI handles, and single-instance mutex protection.
- **Smart Automation** — Optional threshold-based and interval-based auto-cleaning with cooldown protection, on-demand elevation, `TaskbarCreated` recovery, and 7 built-in languages (`zh-CN` / `zh-TW` / `en-US` / `ja-JP` / `ko-KR` / `de-DE` / `ru-RU`, auto-detected).

## Why Not GDI or WinUI 3?

| Approach | Typical Idle RAM | Binary Size | High-DPI Tray Text |
| --- | --- | --- | --- |
| Classic C + GDI (e.g. Mem Reduct) | ~2–5 MB | < 1 MB | Jagged / aliased on scaled displays |
| WinUI 3 / Windows App SDK | ~50–80 MB | Tens of MB + runtime | Requires separate tray rendering |
| **MemPure (Rust + Win32 + Direct2D)** | **~1–5 MB idle (trimmed WS)** | **~431 KB (incl. icon)** | **Crisp grayscale anti-aliased Direct2D** |

## Usage & CLI Flags

- **Left-click tray icon**: Toggle the Windows 11 Flyout panel
- **Middle-click tray icon**: Clean memory immediately
- **Right-click tray icon**: Dark-mode context menu (Clean, Cleaning regions, Threshold, Interval, Settings, Restart as Admin, Exit)

CLI flags:

```powershell
mempure.exe --version   # Print version and exit
mempure.exe --stats     # Print live memory statistics as JSON/text and exit
mempure.exe --clean     # Run a one-shot memory clean (respecting saved config) and exit
```

Configuration is saved to `%APPDATA%\MemPure\config.json` and unexpected crashes are automatically logged to `%APPDATA%\MemPure\crash.log`. **Portable mode**: if a `portable` marker file or `config.json` exists next to `mempure.exe` (included automatically in the portable `.zip` / `.7z` archives), MemPure stores `config.json` and `crash.log` in that folder instead; the Setup installer uses `%APPDATA%\MemPure`.

## Build from Source

Requires Rust (`stable-x86_64-pc-windows-msvc`) and Visual Studio C++ Build Tools (Windows 10/11 SDK).

```powershell
cargo test
cargo build --release
```

The optimized single executable is written to `target\release\mempure.exe`.

## License

MIT License — see [LICENSE](LICENSE).
