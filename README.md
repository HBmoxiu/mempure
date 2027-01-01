# MemPure

<p align="center">
  <strong>Ultra-lightweight native Windows 11 memory monitor &amp; optimizer written in Rust.</strong><br>
  <strong>极致轻量的 Rust 原生 Windows 11 内存监控与清理工具。</strong>
</p>

<p align="center">
  <img alt="Rust" src="https://img.shields.io/badge/Rust-2021-orange?logo=rust">
  <img alt="Platform" src="https://img.shields.io/badge/Platform-Windows%2010%2F11-0078D4?logo=windows">
  <img alt="License" src="https://img.shields.io/badge/License-MIT-green">
  <img alt="Direct2D" src="https://img.shields.io/badge/Render-Direct2D%20%2B%20DirectWrite-512BD4">
</p>

---

## English

**MemPure** is a modern, ultra-lightweight alternative to classic Windows memory cleaners like Mem Reduct. It keeps the tiny footprint of a native Win32 utility while replacing blurry/jagged GDI tray text with **Direct2D + DirectWrite grayscale anti-aliased rendering** and a **Windows 11 Acrylic flyout panel**.

### Highlights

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
- **Unified Win11 Acrylic Flyout with Embedded 3-Tab Settings** — Compact `420 × 336` DIP Overview panel that smoothly glides vertically to `420 × 480` DIP for the embedded Settings panel: General (Autostart, Start Minimized, Confirm Clean, Skip UAC Task, Language dropdown), Memory Cleaning (8 regions with aggressive ones at the bottom + warning prompt, auto threshold & interval with direct keyboard entry + `−/+` steppers), and Tray Icon (warn/danger thresholds & alert pill colors, auto/custom text color, native font picker, left/middle click actions). Crash diagnostics are recorded automatically to `%APPDATA%\MemPure\crash.log`.
- **Dark-Mode Context Menu & Multi-Line Tooltip** — Follows Windows dark/light theme via `uxtheme.dll`, anchors safely above the taskbar even right after pressing the Win key, and shows a crisp 3-line hover tooltip (Physical / Virtual / System WS).
- **Zero Bloat & Safe by Design** — Zero external crates beyond `windows` (built-in minimal JSON parser, no `serde`/`serde_json`), embedded multi-resolution Fluent `.ico` & `VERSIONINFO`, cached DirectWrite `IDWriteTextFormat`, software Direct2D flyout (no ~100 MB GPU driver load), automatic `Drop` cleanup for COM/GDI handles, and single-instance mutex protection.
- **Smart Automation** — Optional threshold-based and interval-based auto-cleaning with cooldown protection, `TaskbarCreated` recovery, and 7 built-in languages (`zh-CN` / `zh-TW` / `en-US` / `ja-JP` / `ko-KR` / `de-DE` / `ru-RU`, auto-detected).

### Why Not GDI or WinUI 3?

| Approach | Typical Idle RAM | Binary Size | High-DPI Tray Text |
| --- | --- | --- | --- |
| Classic C + GDI (e.g. Mem Reduct) | ~2–5 MB | < 1 MB | Jagged / aliased on scaled displays |
| WinUI 3 / Windows App SDK | ~50–80 MB | Tens of MB + runtime | Requires separate tray rendering |
| **MemPure (Rust + Win32 + Direct2D)** | **~1–5 MB idle (trimmed WS)** | **~431 KB (incl. icon)** | **Crisp grayscale anti-aliased Direct2D** |

### Usage & CLI Flags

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

### Build from Source

Requires Rust (`stable-x86_64-pc-windows-msvc`) and Visual Studio C++ Build Tools (Windows 10/11 SDK).

```powershell
cargo test
cargo build --release
```

The optimized single executable is written to `target\release\mempure.exe`.

---

## 简体中文

**MemPure** 是一款受 Mem Reduct 启发、使用 **Rust + 原生 Win32 + Direct2D/DirectWrite** 编写的极致轻量 Windows 11 内存监控与清理工具。在保持几 MB 内存占用与单文件超小体积的同时，彻底解决老式 GDI 托盘数字在高分屏下的锯齿问题，并提供 Win11 原生 Acrylic 磨砂浮窗。

### 核心特性

- **高清无锯齿托盘数字**：通过 WIC + Direct2D + DirectWrite（透明通道专用灰度抗锯齿）按屏幕真实 DPI 渲染，在 100% / 125% / 150% / 200% 缩放下边缘均清晰平滑。
- **一体式 Win11 Acrylic 浮窗（内嵌 3 页设置）**：概览面板（`420 × 336` DIP）点击「设置」原地平滑滑出至 `420 × 480` DIP 内嵌设置：常规（开机自启、最小化启动、清理前确认、跳过 UAC 计划任务、语言下拉菜单）、内存清理（8 个原生内存区域，高风险项置底并弹窗警告；阈值/定时自动清理并支持直接键入与 `−/+` 步进）、托盘图标（警告/危险阈值与胶囊颜色、自动/自定义字色、系统字体选择、左/中键动作）。程序崩溃信息会自动记录到 `%APPDATA%\MemPure\crash.log`。
- **深色右键菜单与多行悬停提示**：跟随系统深浅主题，避免被任务栏遮挡，悬停展示精简 3 行关键信息（物理内存 / 虚拟内存 / 系统工作集）。
- **极致轻量 & 零泄漏**：仅依赖 `windows` 官方 crate（内置零依赖 JSON 解析器，无 `serde`/`serde_json`）、内嵌多分辨率 Fluent `.ico` 图标与版本信息、缓存 DirectWrite `IDWriteTextFormat`、软件渲染 Direct2D 浮窗（显著降低显存/驱动常驻与句柄数）；Rust 所有权自动释放 GDI/COM 句柄，支持 `TaskbarCreated` 自动重建托盘。
- **实用功能**：阈值/定时自动清理（带冷却防循环）、按需管理员提权、开机自启、7 国语言自动适配（简体中文 / 繁體中文 / English / 日本語 / 한국어 / Deutsch / Русский）。

### 快捷操作

- **左键单击托盘**：打开 / 隐藏浮窗面板
- **中键单击托盘**：立即清理内存
- **右键单击托盘**：深色菜单（清理内存 / 清理区域 / 清理界限 / 清理间隔 / 设置 / 以管理员身份重启 / 退出）

命令行参数：`--version`、`--stats`、`--clean`。配置文件位于 `%APPDATA%\MemPure\config.json`，崩溃日志自动写入 `%APPDATA%\MemPure\crash.log`。**便携模式**：若 `mempure.exe` 同目录下存在 `portable` 标记文件或 `config.json`（便携版 `.zip` / `.7z` 已内置），配置与崩溃日志将保存在程序所在目录；安装包（Setup）版本默认使用 `%APPDATA%\MemPure`。

### 从源码编译

需要 Rust（`stable-x86_64-pc-windows-msvc`）以及 MSVC Build Tools / Windows SDK：

```powershell
cargo test
cargo build --release
```

生成产物位于 `target\release\mempure.exe`。

## License

MIT License — see [LICENSE](LICENSE).
