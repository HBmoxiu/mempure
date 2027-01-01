# MemPure

<p align="center">
  <strong>极致轻量的 Rust 原生 Windows 11 内存监控与清理工具。</strong>
</p>

<p align="center">
  <img alt="Rust" src="https://img.shields.io/badge/Rust-2021-orange?logo=rust">
  <img alt="Platform" src="https://img.shields.io/badge/Platform-Windows%2010%2F11-0078D4?logo=windows">
  <img alt="License" src="https://img.shields.io/badge/License-MIT-green">
  <img alt="Direct2D" src="https://img.shields.io/badge/Render-Direct2D%20%2B%20DirectWrite-512BD4">
</p>

<p align="center">
  <strong>简体中文</strong> | <a href="README_en.md">English</a>
</p>

---

**MemPure** 是一款受 Mem Reduct 启发、使用 **Rust + 原生 Win32 + Direct2D/DirectWrite** 编写的极致轻量 Windows 11 内存监控与清理工具。在保持几 MB 内存占用与单文件超小体积的同时，彻底解决老式 GDI 托盘数字在高分屏下的锯齿问题，并提供 Win11 原生 Acrylic 磨砂浮窗。

## 下载安装

前往 [Releases 页面](https://github.com/HBmoxiu/mempure/releases) 下载最新版本：

- **安装包（`MemPure-v*-x64-setup.exe`）**：默认当前用户安装，可选桌面快捷方式与开机自启，卸载时自动清理自启项与 Skip-UAC 计划任务；配置保存于 `%APPDATA%\MemPure`。
- **便携版（`MemPure-v*-x64-portable.zip` / `.7z`）**：解压即用，内置 `portable` 标记文件；配置与崩溃日志保存在程序所在目录。
- **校验清单（`SHA256SUMS.txt`）**：提供各发布包的 SHA-256 校验值。

## 核心特性

- **高清无锯齿托盘数字**：通过 WIC + Direct2D + DirectWrite（透明通道专用灰度抗锯齿 `D2D1_TEXT_ANTIALIAS_MODE_GRAYSCALE`）按屏幕真实 `GetSystemMetricsForDpi(SM_CXSMICON, dpi)` 渲染，在 100% / 125% / 150% / 200% 缩放下边缘均清晰平滑。平时仅显示透明数字，达到警告/危险阈值时切换为琥珀橙/红色圆角胶囊背景。
- **Windows 11 原生 Acrylic 浮窗**：紧凑的 `420 × 336` DIP 瞬态浮窗，使用 `DWMWA_SYSTEMBACKDROP_TYPE`（`DWMSBT_TRANSIENTWINDOW`）、圆角窗口并自动跟随系统深浅主题（Windows 10 自动优雅回退）。
- **完整原生内存清理（8 个区域）**：通过 `ntdll.dll!NtSetSystemInformation` 与卷缓存刷新清理：
  - 工作集（`MemoryEmptyWorkingSets`）
  - 系统文件缓存（`SystemFileCacheInformation`）
  - 修改页面列表（`MemoryFlushModifiedList`）
  - 备用列表（`MemoryPurgeStandbyList`）
  - 低优先级备用列表（`MemoryPurgeLowPriorityStandbyList`）
  - 修改文件缓存（固定卷 `FlushFileBuffers`）
  - 注册表缓存（`SystemRegistryReconciliationInformation`，Win8.1+）
  - 合并内存列表（`SystemCombinePhysicalMemoryInformation`）
- **一体式浮窗与内嵌 3 页设置**：概览面板（`420 × 336` DIP）点击「设置」原地平滑滑出至 `420 × 480` DIP 内嵌设置：
  - **常规**：开机自启、最小化启动、清理前手动确认、跳过 UAC 计划任务、语言下拉菜单；
  - **内存清理**：8 个原生内存区域（高风险项置底并默认关闭，开启时弹窗提醒），以及支持直接键入与 `−/+` 步进的阈值/定时自动清理；
  - **托盘图标**：警告/危险阈值与胶囊颜色、自动/自定义字色、系统字体选择、左/中键动作。
- **深色右键菜单与多行悬停提示**：通过 `uxtheme.dll` 跟随系统深浅主题，避免被任务栏遮挡（即使先按 Win 键再右键也能正常定位），悬停展示精简 3 行关键信息（物理内存 / 虚拟内存 / 系统工作集）。
- **极致轻量 & 零泄漏**：仅依赖 `windows` 官方 crate（内置零依赖 JSON 解析器，无 `serde`/`serde_json`）、内嵌多分辨率 `"67"` 描边 `.ico` 图标与版本信息、缓存 DirectWrite `IDWriteTextFormat`、软件渲染 Direct2D 浮窗（避免拉起 ~100 MB 显卡驱动常驻）；Rust `Drop` 自动释放 GDI/COM 句柄，支持单实例互斥锁保护。
- **智能自动化**：支持带冷却防循环的阈值/定时自动清理、按需管理员提权、`TaskbarCreated` 资源管理器重启后自动重建托盘，内置 7 国语言自动适配（简体中文 / 繁體中文 / English / 日本語 / 한국어 / Deutsch / Русский）。

## 为什么不用 GDI 或 WinUI 3？

| 方案 | 典型空闲内存 | 二进制体积 | 高分屏托盘文字 |
| --- | --- | --- | --- |
| 传统 C + GDI（如 Mem Reduct） | ~2–5 MB | < 1 MB | 缩放屏下有锯齿/发虚 |
| WinUI 3 / Windows App SDK | ~50–80 MB | 数十 MB + 运行时 | 仍需单独绘制托盘 |
| **MemPure（Rust + Win32 + Direct2D）** | **~1–5 MB（裁剪 WS）** | **~381 KB（含图标）** | **高清灰度抗锯齿 Direct2D** |

## 快捷操作与命令行参数

- **左键单击托盘**：打开 / 隐藏浮窗面板
- **中键单击托盘**：立即清理内存
- **右键单击托盘**：深色菜单（清理内存 / 清理区域 / 清理界限 / 清理间隔 / 设置 / 以管理员身份重启 / 退出）

命令行参数：

```powershell
mempure.exe --version   # 打印版本号并退出
mempure.exe --stats     # 输出实时内存统计信息并退出
mempure.exe --clean     # 按当前配置执行一次内存清理并退出
```

配置文件默认位于 `%APPDATA%\MemPure\config.json`，异常崩溃日志自动写入 `%APPDATA%\MemPure\crash.log`。**便携模式**：若 `mempure.exe` 同目录下存在 `portable` 标记文件或 `config.json`（便携版 `.zip` / `.7z` 已内置），配置与崩溃日志将保存在程序所在目录；安装包（Setup）版本默认使用 `%APPDATA%\MemPure`。

## 从源码编译

需要 Rust（`stable-x86_64-pc-windows-msvc`）以及 Visual Studio C++ Build Tools（Windows 10/11 SDK）：

```powershell
cargo test
cargo build --release
```

优化后的单文件可执行程序位于 `target\release\mempure.exe`。

## 开源协议

MIT License — 详见 [LICENSE](LICENSE)。
