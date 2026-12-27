<h1 align="center">WinDrift</h1>
<p align="center">A native Windows 11 desktop shell built in Rust and DirectComposition: a floating bar of glass islands, and one pill that turns into whatever you need.</p>

<p align="center">
  <img src="https://img.shields.io/badge/Rust-1.90%2B-DEA584?logo=rust&logoColor=white" alt="Rust 1.90+" />
  <img src="https://img.shields.io/badge/Windows%2011-x64-0078D6?logo=windows11&logoColor=white" alt="Windows 11 x64" />
  <img src="https://img.shields.io/badge/DirectComposition-Direct2D%20%2F%20DirectWrite%20%2F%20D3D11-5C2D91" alt="DirectComposition, Direct2D, DirectWrite, Direct3D 11" />
  <img src="https://img.shields.io/badge/Win32%20%26%20WinRT-windows--rs%200.62-0078D4" alt="Win32 and WinRT via windows-rs 0.62" />
  <img src="https://img.shields.io/badge/License-GPL--3.0-blue" alt="GPL-3.0 License" />
</p>

![Dark theme: quick settings, home panel, and Start above the bar](docs/images/dark.jpg)

WinDrift replaces the taskbar, the Start menu, Alt+Tab, and quick settings with a single native program written in Rust and rendered directly by Windows' compositor. No browser engine, no background service, no account.

> **State: 0.6, early.** It is careful with your taskbar, but expect rough edges. `windrift --try` starts it alongside the normal Windows taskbar and changes nothing.

## Tech Stack

| Layer | Technologies |
|---|---|
| **Language & Build** | [Rust](https://www.rust-lang.org/) (Edition 2021, MSRV 1.90+), Cargo 6-crate workspace, `winresource` |
| **Graphics & UI Compositing** | DirectComposition, Direct2D, DirectWrite, Direct3D 11, DXGI, WIC (zero WebView / Electron) |
| **Windows Integration** | Win32 & WinRT via [`windows-rs`](https://github.com/microsoft/windows-rs) (`0.62.2`) — DWM, Shell/COM, UI Automation, Task Scheduler, Named Pipes, WinHTTP, Core Audio, WinRT Notifications & Media |
| **Data & Parsing** | `serde`, `serde_json`, `toml`, native Windows SQLite (`winsqlite3`), pure-Rust CFBF/OLE & `.lnk` Jump List parser |
| **Target Platform** | Windows 11 (`x64`) |

## Features

### Floating Glass Bar & Islands
- **Modular islands:** Apps, Status (clock, weather, network, volume, battery with hover tooltips), Pill, Disks (free space or live activity), Memory, CPU, Network, AI plan limits, GitHub activity, Screen time, Wallpaper, Pinned tray icons, and an optional **Show desktop** corner button.
- **Layout control:** Drag islands directly on the bar, reorder with arrows or layout presets in *Settings → Bar*, and toggle **Lock dock layout** to prevent accidental island reordering while keeping app icon reordering and window previews working.
- **Multi-monitor & auto-hide:** Display on every screen or the main monitor only, choose whether each bar shows all open apps or only apps on that screen, place at the top or bottom, and auto-hide always or only when a window reaches it.
- **App previews & taskbar behavior:** Adjustable app icon size (16–32 px), magnification under the pointer, multi-window indicator bars (up to 3), hover window previews with configurable hover speed and **Preview window order** (*Recent* or *Opened*), inline playback controls for media players, drag previews across screens (or press `Esc` to cancel), and optional middle-click to close an app.
- **Floating panels:** Toggle *Settings → Bar → Floating panels* to open Start, search, quick settings, and other panels above (or below) the bar without shifting its icons.

### Native-Style Context Menus & Jump Lists
- **App Jump Lists:** Right-click apps on the bar to access Windows Jump Lists parsed directly from `.customDestinations-ms` and `.automaticDestinations-ms` (up to 6 recent/pinned items and 4 tasks), plus pinning, running as administrator, icon customization, and window closing.
- **Status icon menus:** Right-click the Battery, Network, or Clock indicators to jump straight to the matching Windows Settings page.
- **Power User menu (`Win+X`):** Right-click Start or press `Win+X` for the 17-item Windows 11 Power User menu organized in three groups.

### The Pill & Home Panel
- **Adaptive resting display:** Configure the pill's idle state as *Dynamic*, *Greeting*, or *Icon only*, and toggle inline music display inside the pill.
- **Live activities:** Audio waveform while music plays, running timer/focus mode, upcoming events, notification previews, volume/brightness feedback, microphone/camera privacy indicators, detected one-time login codes, and T3 Code agent status.
- **Home panel:** Opens to **Notifications** by default with reliable *Clear everything* dismissal tracking, alongside **To do** and **Stash** (recent clipboard items and dropped files) with pinned *Clear everything* actions, media controls with seeking, timer/focus, and calendar quick-add (supports English and Vietnamese, e.g. `"Dentist at 3 pm tomorrow"` or `"Nha sĩ ngày mai lúc 15:30"`).

### Start Menu & Search (`Win`)
- **Two Start layouts:** Choose between the **Windows 11 (25H2-style)** layout and the classic compact layout in *Settings → Start and search*.
- **Organized & fast:** Pinned apps, frecency-ranked recommendations (7-day half-life), and **All apps** with **Category**, **Grid**, and **List** views. Automatic categorization groups apps cleanly and collapses Start Menu `.lnk` subfolders into expandable folder tiles.
- **Smooth modal overlays:** Category and subfolder popovers render as dedicated DirectComposition modal layers with spring animations from the clicked tile, scrim fade, reduced-motion / Calm support, and UI Automation accessibility.
- **Instant search:** Find apps, Steam games, Windows settings, indexed files across disks, math expressions, timers (`timer 10` / `hẹn giờ 10`), web shortcuts (`yt`, `gh`, `wiki`, `maps`, `so`, `crates`), URLs, and web searches. *Open file location* in Start reveals the `.lnk` shortcut directly.

### Clipboard History (`Win+V`) & Screenshots
- Texts, links, colors, files, and image previews you can actually see.
- Search, filter by type (*All*, *Pictures*, *Texts*, *Files*, *Code*), arrow-key navigate, `Enter` to paste straight back into your previous window, `Ctrl+P` to keep permanently.
- Screenshots fly into the pill for a few seconds so you can drag them directly into a chat or folder, or hover to inspect and annotate.

![The clipboard list and a screenshot in the pill](docs/images/clipboard.jpg)

### Alt+Tab Window Switcher
- Live window thumbnails with a snappy, non-overshooting selection ring.
- Type to filter, press a number key to jump, click the top close button (or press `Delete`) to close without covering the thumbnail, and click outside the switcher to cancel without switching windows.

### AI Plan Limits & Agents
- Track usage across accounts from a single compact island (rings, numbers, or names). Clicking shows remaining/used limits, reset timers, and projected pace.
- Built-in local sources:
  - **Antigravity:** auto-detects installed surfaces and reads `agy usage --json` (cached), with *Two cards* / *One card* layout and optional custom `agy.exe` or exported JSON path.
  - **T3 Code:** reads all accounts configured in T3 Code.
  - **Claude app & Claude Code:** reads limits from the Claude desktop app or connects via `--claude-statusline` (no login required).
  - **Codex:** reads local usage data written by Codex.
  - **Custom sources:** local JSON files or `https://` endpoints ([schema below](#custom-ai-limits)).
- **Agents:** Optional T3 Code agent notifications in the pill when an agent finishes, asks a question, or needs permission.

### Quick Settings (`Win+A`)
- Wi-Fi (with manual refresh), Bluetooth, sound output switcher, per-app volume mixer, brightness (including HDR and external monitors) and volume sliders with live `%` readout, power mode, color picker, night light, cast, accessibility, and background notification-area (tray) icons.
- Pin frequently used tray icons directly to the bar via *Pin icons* in quick settings or *Settings → Bar → Tray icons*.

![Light theme: weather, home panel, and Start](docs/images/light.jpg)

### Appearance, Languages & Accessibility
- **Dark, Light, and Auto themes** with *Live*, *Wallpaper*, or *Solid* glass backgrounds, automatic wallpaper or Windows accent colors, and custom installed fonts.
- **Responsive motion:** *Springy* or *Calm* style across three speeds (*Relaxed*, *Normal*, *Snappy*), automatically disabled when Windows animation effects are off.
- **Languages:** **English** and **Vietnamese** (automatic from Windows locale or manually selected in *Settings → General*).
- **Accessible:** Full keyboard navigation and UI Automation names/values for screen readers.

## Keyboard Shortcuts

| Keys | Action |
|---|---|
| <kbd>Win</kbd> or <kbd>Ctrl</kbd>+<kbd>Esc</kbd> | Open Start and search |
| <kbd>Win</kbd>+<kbd>1</kbd>…<kbd>9</kbd> | Open or switch to that app on the bar (with <kbd>Shift</kbd> for a new window) |
| <kbd>Win</kbd>+<kbd>A</kbd> | Quick settings |
| <kbd>Win</kbd>+<kbd>N</kbd> | Notifications in the home panel |
| <kbd>Win</kbd>+<kbd>B</kbd> | Focus the first tray icon in quick settings (arrows to move, <kbd>Shift</kbd>+<kbd>F10</kbd> or Menu key for its menu) |
| <kbd>Win</kbd>+<kbd>V</kbd> | Clipboard history (<kbd>Ctrl</kbd>+<kbd>Enter</kbd> copy only, <kbd>Ctrl</kbd>+<kbd>P</kbd> pin, <kbd>Ctrl</kbd>+<kbd>Tab</kbd> filter) |
| <kbd>Win</kbd>+<kbd>Ctrl</kbd>+<kbd>V</kbd> | Volume of each app and audio output |
| <kbd>Win</kbd>+<kbd>X</kbd> | Power user menu (17 Windows 11 items) |
| <kbd>Alt</kbd>+<kbd>Tab</kbd> | Live window switcher (type to filter, <kbd>Del</kbd> to close, click outside to cancel) |
| Middle-click an app | New window by default, or close all its windows when enabled in *Settings → Bar* |
| Drag a window preview | Move the window there or to another screen (<kbd>Esc</kbd> puts it back) |
| Right-click | Context menu / Jump List (<kbd>Shift</kbd>+right-click a tray icon to pin, unpin, or end its program) |

Every captured system key can be handed back to Windows individually in *Settings → Shortcuts*.

## Your Taskbar Always Comes Back

Replacing part of the shell must never leave you without a taskbar:

- The previous taskbar state is recorded **before** it is hidden.
- A tiny guard process watches the main process. If WinDrift quits, crashes, or is force-killed (even with its process tree), the guard restores the Windows taskbar immediately. After a crash, it also restarts WinDrift unless it had been running for less than a minute.
- No system files are touched, nothing is injected into other processes, and no administrator privileges are required for the main shell (optional split-privilege key hook helper enables shortcuts over administrator windows).
- Emergency recovery: `windrift --restore`.

## Building & Running

Download `windrift.exe` from the [latest release](https://github.com/MinhMPT/WinDrift/releases/latest), or build it from source.

WinDrift targets **Windows 11 (x64)**. To build from source, install [Rust](https://rustup.rs) (1.90+) and the Visual Studio C++ build tools.

```powershell
# Fast build (quick iteration, release-class speed) -> target\fast\windrift.exe
cargo build --profile fast -p smooth-shell

# Optimized release build -> target\release\windrift.exe
cargo build --release -p smooth-shell
```

**Updates** are built in and point to [GitHub Releases](https://github.com/MinhMPT/WinDrift/releases). Automatic update checks are off by default; turn them on in *Settings → About* to be notified in the pill when a new version is published. Nothing is installed without your click, and if a new version fails to start, the previous one is restored automatically.

### Command-Line Options

```text
windrift.exe              start, or open settings of the running copy
windrift.exe --try        run alongside the Windows taskbar; no keys taken
windrift.exe --install    copy to your programs folder and create a shortcut
windrift.exe --uninstall  remove that installed copy
windrift.exe --quit       stop the running copy
windrift.exe --restore    bring the Windows taskbar back
windrift.exe --version    print version
```

Settings, notes, clipboard history, and screen time live in `%LOCALAPPDATA%\WinDrift` (override with `WINDRIFT_HOME`); `config.toml` can also be edited directly. Uninstalling cleans up helper tasks, backups, and temporary update files.

## Privacy

There is no telemetry and no account. Automatic update checks are disabled by default; when enabled in *Settings → About*, WinDrift checks [GitHub Releases](https://github.com/MinhMPT/WinDrift/releases) a few times a day without sending personal data. Optional features only go online when you turn them on:

| Feature | Destination & Data |
|---|---|
| Updates *(off by default)* | Release check to [GitHub Releases](https://github.com/MinhMPT/WinDrift/releases) when enabled |
| Weather | Your town search and selected coordinates, sent to [Open-Meteo](https://open-meteo.com) |
| GitHub activity | Public contributions page for the username you enter |
| Calendars | Private `.ics` URLs you add |
| Custom AI limits | `https://` URLs you add, if any |

One-time login codes are detected locally from Windows notifications and are never written to disk unless pinned. Clipboard history (including images) is stored only on your PC, skips content marked private by password managers, and can be turned off in *Settings → Privacy*. Notifications are only read while the home panel, the pill, login codes, or notification sound need them. AI plan limits read local files/CLI outputs only.

## Code Signing

Free code signing for official releases is provided by [SignPath.io](https://about.signpath.io/), certificate by [SignPath Foundation](https://signpath.org/). See [SECURITY.md](SECURITY.md) for the code signing policy, team roles, and vulnerability reporting instructions.

## Custom AI Limits

*Settings → AI limits → Something else* accepts a local JSON file path or an `https://` URL:

```json
{
  "name": "Budget",
  "windows": [{ "label": "Tokens", "used": 40, "of": 200, "resets_at": "2027-02-01", "minutes": 43200 }]
}
```

`used` is a percentage unless `of` is provided. `resets_at` (date/ISO string or Unix seconds) and `minutes` (window length) are optional. For multiple accounts, return a JSON array of these objects or `{"accounts": [...]}`.

## Known Limits

- Virtual desktops and `Win+Tab` remain handled by Windows.
- Night light and Cast have no public toggle API, so their tiles open the corresponding Windows Settings pages.
- When an elevated (administrator) window is focused, Windows prevents standard-privilege apps from intercepting global keys like `Win` and `Alt+Tab`.
- Hardware-dependent features (battery, laptop panel brightness, joining Wi-Fi networks) have limited real-hardware coverage.
- Untested: touch screens, IME edge cases, exclusive fullscreen games, and ARM64.

## Project Structure

| Crate | Responsibility |
|---|---|
| [`crates/motion`](crates/motion) | Interruptible spring animations |
| [`crates/shapes`](crates/shapes) | Color math, wallpaper palettes, geometry primitives |
| [`crates/compose`](crates/compose) | Glass, shadows, text, and compositor springs on Windows DirectComposition |
| [`crates/core`](crates/core) | Pure, unit-tested logic (config, i18n, search, Start categorization, quick-add, OTP codes, AI usage, releases) |
| [`crates/platform`](crates/platform) | Windows integration (windows, audio, media, notifications, Jump Lists, tray, taskbar, network) |
| [`crates/shell`](crates/shell) | Main `windrift.exe` desktop shell and views |

See [docs/DESIGN.md](docs/DESIGN.md) for architecture details and [CONTRIBUTING.md](CONTRIBUTING.md) for development checks.

## License

WinDrift is free software under the [GNU GPL, version 3](LICENSE) (forked from [Smooth](https://github.com/fursonek/smooth) by [fursonek](https://github.com/fursonek), licensed under GPL-3.0). The library crates `motion`, `shapes`, and `compose` are dual-licensed under MIT or Apache 2.0. Weather data is provided by [Open-Meteo](https://open-meteo.com) (CC BY 4.0).

WinDrift is an independent project, not affiliated with or endorsed by Microsoft. Windows is a trademark of Microsoft.
