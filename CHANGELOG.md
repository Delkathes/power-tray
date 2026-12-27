# Changelog

All notable changes to this project are documented here. The format follows [Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and this project follows [Semantic Versioning](https://semver.org/).

## [0.1.0] - 2026-12-27

### Added

- Tray icon with left-click cycling through Power saver, Balanced, and High performance (missing plans are skipped).
- Right-click menu listing every installed power plan with the active plan checked, refreshed whenever the menu opens.
- Runtime-drawn tray icons and tooltips that follow the active plan within one second, including changes made in Windows Settings.
- `Start with Windows` toggle backed by `HKCU\Software\Microsoft\Windows\CurrentVersion\Run\PowerTray`.
- Single-instance guard, no console window, no telemetry, and no network access.
- Error and panic logging to `%LOCALAPPDATA%\power-tray\power-tray.log`.
- Embedded application icon and Windows version metadata.
- Per-user Inno Setup installer with optional autostart task, Start Menu shortcut, optional desktop shortcut, and clean uninstall.
- Portable x64 archive, SHA-256 checksums, GitHub Actions CI and tag-driven release workflow.
