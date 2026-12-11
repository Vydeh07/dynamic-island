
<div align="center">

<img src="assets/app.ico" width="96" alt="Dynamic Island Logo">

# Dynamic Island for Windows

**A lightweight, native desktop companion built with Rust and Win32.**

Music. System monitoring. Productivity.
All accessible from a compact desktop island.

![Version](https://img.shields.io/badge/version-1.0.0-brightgreen)
![Rust](https://img.shields.io/badge/Rust-2024-orange)
![Platform](https://img.shields.io/badge/platform-Windows-blue)
![Architecture](https://img.shields.io/badge/architecture-x64-lightgrey)
![Size](https://img.shields.io/badge/size-635%20KiB-success)
![RAM](https://img.shields.io/badge/idle%20RAM-12.63%20MiB-success)

[![Download Dynamic Island](https://img.shields.io/badge/Download-Dynamic%20Island-2ea44f?style=for-the-badge&logo=windows)](https://github.com/Vydeh07/dynamic-island/releases/latest/download/DynamicIsland.exe)

[Features](#features) •
[Installation](#installation) •
[Usage](#usage) •
[Performance](#performance) •
[Build from Source](#build-from-source)

</div>

---

## Overview

Dynamic Island for Windows is a compact, always-on-top
desktop utility inspired by the Dynamic Island interaction
concept.

Built entirely with Rust and native Windows APIs, it provides
quick access to media controls, hardware statistics, system
volume, productivity tools and essential system information.

Unlike applications built using heavyweight web frameworks,
Dynamic Island renders directly through Win32 and GDI.

No Electron. No embedded browser. No mandatory installer.

## Screenshots

<div align="center">

| Collapsed Island | System Dashboard |
|:---:|:---:|
| <img src="assets/screenshots/collapsed.png" width="400"> | <img src="assets/screenshots/dashboard.png" width="400"> |

| Media Player | Pomodoro Timer |
|:---:|:---:|
| <img src="assets/screenshots/media.png" width="400"> | <img src="assets/screenshots/pomodoro.png" width="400"> |

</div>

---

## Features

### Native Desktop Interface

- Compact, always-on-top desktop island.
- Smooth hover-based expansion and collapse.
- Rounded corners with per-pixel alpha transparency.
- Automatic fullscreen detection.
- Alt-key click-through and visual transparency.
- Single-instance protection.
- Console-free production executable.

### Media Integration

- Windows Global System Media Transport Controls integration.
- Support for compatible media sessions, including Spotify
  running in supported browsers.
- Track title and artist information.
- Album artwork.
- Adaptive artwork-based accent colours.
- Play, pause, next and previous controls.
- Playback progress and seeking where supported.
- Animated playback waveform.

### System Monitoring

- Real-time CPU utilization.
- GPU engine utilization.
- Physical RAM usage.
- Battery percentage and charging information.
- System clock and date.
- System volume slider.
- Mute and unmute controls.

### Productivity

- 50-minute focus sessions.
- 2-hour deep-focus sessions.
- 10-minute breaks.
- Start, pause, resume and reset functionality.
- Audio notification on timer completion.
- Quick access to ChatGPT, Claude, YouTube and Spotify.

## Installation

1. Open the repository's GitHub Releases section.
2. Download `DynamicIsland.exe` from the latest release.
3. Double-click the executable.

No installation is required.

Administrator privileges are not required.

The application is currently unsigned. Windows may display
a security reputation warning for downloaded executables.
Verify the release source and checksum before running it.

## System Requirements

| Requirement | Specification |
|---|---|
| Operating system | Windows 10 or Windows 11 |
| Architecture | x86-64 |
| Administrator privileges | Not required |
| Internet | Optional for core functionality |
| Installation | Not required |

The application has been tested on Windows 10 22H2 x64.
Windows 11 compatibility has not been independently verified.

## Usage

| Action | Interaction |
|---|---|
| Expand island | Hover over the island |
| Collapse island | Move the cursor away |
| Access underlying windows | Hold Alt |
| Restore normal interaction | Release Alt |
| Control media | Use expanded playback controls |
| Adjust volume | Use the volume slider |
| Open a website | Select its shortcut |
| Start a focus session | Select the Pomodoro shortcut |
| Close application | Right-click the island |

The island automatically hides when a supported fullscreen
window is detected and reappears after leaving fullscreen.

Media playback and focus sessions continue while the island
is hidden.

## Performance

Dynamic Island is designed to minimize resource consumption.

The following measurements were collected from an optimized
release build during a 120.6-second interactive stress test.

| Metric | Measured result |
|---|---:|
| Initial idle working set | 12.63 MiB |
| Maximum sampled working set | 21.88 MiB |
| Maximum private memory | 7.66 MiB |
| Average CPU utilization | 0.1101% |
| Maximum sampled CPU utilization | 0.5815% |
| Maximum sampled GDI objects | 12 |
| Final packaged executable | 635 KiB |

CPU utilization is normalized across all logical processors.

The benchmark was performed on a Windows 10 x64 computer
with 8 logical processors and approximately 8 GB of RAM.

The packaged executable size was measured separately.

Actual performance may vary depending on hardware, active
media sessions and system configuration.

### Optimization Techniques

- Native Win32 window management.
- GDI rendering without a heavyweight graphics framework.
- Reusable DIB rendering buffers.
- Per-pixel premultiplied alpha composition.
- Optimized rounded-corner coverage calculations.
- Adaptive keyboard-state polling.
- Event-driven media updates with fallback polling.
- Reusable GPU performance-counter buffers.
- Conditional hardware monitoring.
- Suspension of unnecessary rendering during fullscreen use.
- Explicit cleanup of native Windows resources.

## Architecture

```mermaid
flowchart TD
    A[Native Win32 Window] --> B[Window State Controller]
    B --> C[Rendering Pipeline]
    B --> D[Media Service]
    B --> E[Hardware Monitor]
    B --> F[Audio Controller]
    B --> G[Pomodoro Controller]
    B --> H[Fullscreen and Input Detection]

    C --> I[Reusable DIB Buffer]
    I --> J[Layered Window]

    D --> K[Windows GSMTC]
    E --> L[Windows System APIs and PDH]
    F --> M[Windows Core Audio]
```

## Project Structure

```text
dynamic-island/
├── assets/
│   └── app.ico
├── src/
│   ├── main.rs
│   ├── artwork.rs
│   ├── audio.rs
│   ├── fullscreen.rs
│   ├── gpu.rs
│   ├── hardware.rs
│   ├── media.rs
│   ├── pomodoro.rs
│   ├── render_buffer.rs
│   ├── renderer.rs
│   ├── shortcuts.rs
│   ├── single_instance.rs
│   └── theme.rs
├── build.rs
├── Cargo.toml
├── Cargo.lock
├── CHANGELOG.md
├── LICENSE
└── README.md
```

### Module Responsibilities

| Module | Responsibility |
|---|---|
| main.rs | Window lifecycle, timers and event handling |
| renderer.rs | Native GDI interface rendering |
| render_buffer.rs | Reusable DIB and device-context resources |
| media.rs | Windows media sessions and playback commands |
| artwork.rs | Album artwork processing |
| audio.rs | Windows Core Audio integration |
| hardware.rs | CPU and physical memory monitoring |
| gpu.rs | GPU performance-counter monitoring |
| pomodoro.rs | Focus and break timer state |
| fullscreen.rs | Fullscreen window detection |
| shortcuts.rs | Website shortcuts |
| single_instance.rs | Named mutex and instance protection |
| theme.rs | Colours and rounded-corner coverage |
| build.rs | Windows icon and executable metadata |

## Technology Stack

| Technology | Purpose |
|---|---|
| Rust | Core application logic |
| windows-sys | Native Win32 API bindings |
| windows | Windows Runtime and COM bindings |
| GDI | Native graphics rendering |
| GSMTC | Media session integration |
| Core Audio | System volume management |
| PDH | GPU performance monitoring |
| image | Artwork decoding and processing |
| winresource | Build-time Windows resource embedding |

## Build from Source

### Prerequisites

- Rust stable toolchain with Rust 2024 edition support.
- Windows x64 MSVC toolchain.
- Microsoft Visual Studio C++ Build Tools.
- Windows SDK.
- Git.

### Clone the Repository

```powershell
git clone https://github.com/Vydeh07/dynamic-island.git
cd dynamic-island
```

Replace `Vydeh07` with the repository owner's username.

### Run in Development Mode

```powershell
cargo run --bin dynamic-island
```

### Run Automated Tests

```powershell
cargo test --all-targets
```

### Build the Release Executable

```powershell
cargo build --release --bin dynamic-island
```

The compiled executable will be available at:

```text
target/release/dynamic-island.exe
```

Release builds launch without a console window.
Debug builds retain console output for troubleshooting.

## Launch at Windows Startup

1. Create a shortcut to `DynamicIsland.exe`.
2. Press `Win + R`.
3. Enter `shell:startup`.
4. Move the shortcut into the Startup folder.

Remove the shortcut to disable automatic startup.

## Privacy

Dynamic Island uses local Windows APIs for system information,
media sessions and hardware monitoring.

It does not require an account or a dedicated cloud backend.
Website shortcuts open external services in the browser.

## Known Limitations

- Media functionality depends on support provided by the
  active Windows media session.
- Playback seeking may not be available for all applications.
- The animated waveform is a visual playback indicator,
  not a real-time audio spectrum analyser.
- GPU utilization is calculated using the busiest reported
  GPU engine.
- Hardware readings depend on Windows counter availability.
- Fullscreen detection uses window geometry and may not
  identify every exclusive fullscreen application.
- Multi-monitor behavior is currently centered on the
  primary display.
- Long-duration stability and broader device compatibility
  require further testing.
- The current executable is unsigned.

## Contributing

Bug reports, performance improvements and compatibility
fixes are welcome.

Please include your Windows version, relevant system details
and steps to reproduce an issue when submitting a bug report.

## License

See the [LICENSE](LICENSE) file for licensing information.

## Disclaimer

This is an independent desktop utility inspired by the
Dynamic Island interaction concept. It is not affiliated
with, endorsed by, or developed by Apple Inc.

---

<div align="center">

Built with Rust and native Windows APIs.

Designed to stay lightweight.

</div>

