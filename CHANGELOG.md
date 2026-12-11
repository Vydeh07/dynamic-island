
# Changelog

All notable changes to Dynamic Island are documented here.

## [1.0.0] - 2026-12-11

### Added

- Native always-on-top Dynamic Island window.
- Smooth hover-based expansion and collapse.
- Clock, date and battery indicators.
- Windows GSMTC media integration.
- Album artwork and adaptive accent colours.
- Media playback controls and progress seeking.
- Animated playback waveform.
- Native system volume and mute controls.
- CPU, GPU and RAM monitoring.
- ChatGPT, Claude, YouTube and Spotify shortcuts.
- Pomodoro focus and break timers.
- Automatic fullscreen detection.
- Alt-key click-through and transparency.
- Single-instance protection.
- Custom executable icon and version metadata.
- Portable console-free release executable.

### Performance

- Reusable DIB rendering buffers.
- Optimized rounded-corner alpha processing.
- Adaptive Alt-key polling.
- Reusable GPU counter buffers.
- Conditional hardware monitoring.
- Resource cleanup during application shutdown.

### Validation

- Completed 120.6-second interactive stress test.
- Initial idle working set: 12.63 MiB.
- Maximum sampled working set: 21.88 MiB.
- Average CPU utilization: 0.1101%.
- Final executable size: 635 KiB.
- No automated test failures.

### Known Limitations

- Media controls depend on Windows media-session support.
- Windows 11 compatibility is not independently verified.
- Long-duration stability requires further testing.
- The executable is currently unsigned.
