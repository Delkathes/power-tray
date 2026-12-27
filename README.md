# power-tray

[![CI](https://github.com/Delkathes/power-tray/actions/workflows/ci.yml/badge.svg)](https://github.com/Delkathes/power-tray/actions/workflows/ci.yml)
[![Release](https://img.shields.io/github/v/release/Delkathes/power-tray)](https://github.com/Delkathes/power-tray/releases/latest)
[![License: MIT](https://img.shields.io/badge/license-MIT-blue.svg)](LICENSE)

A tiny Windows system tray utility for switching power plans.

- **Left click** cycles `Power saver -> Balanced -> High performance -> Power saver`.
- **Right click** opens a fresh menu with every power plan (active plan checked), `Start with Windows`, and `Exit`.
- The tray icon and tooltip follow the active plan, including changes made from Windows Settings, within one second.
- Only one instance runs; launching the executable again exits quietly.
- No console window, no background service, no telemetry, no network access.

Icons are drawn at runtime: green leaf for saver, blue bars for balanced, orange bolt for performance, slate ring for any other plan. Plans that do not exist on the machine are skipped in the cycle; OEM or custom plans appear in the menu without joining the cycle.

## Install

Requirements: Windows 10 or 11 on x64.

### Installer

Download `power-tray-<version>-x64-setup.exe` from the [latest release](https://github.com/Delkathes/power-tray/releases/latest) and run it.

- Per-user install to `%LOCALAPPDATA%\Programs\Power Tray`; no administrator rights required.
- Creates a Start Menu shortcut and an optional desktop shortcut.
- Optional `Start Power Tray when I sign in` task, enabled by default on first install.
- A running instance is closed before files are replaced, so upgrades install over the previous version.
- Uninstall from Windows Settings > Apps, or from the Start Menu group. Uninstall removes the program files, shortcuts, and the `HKCU\Software\Microsoft\Windows\CurrentVersion\Run\PowerTray` value.

### Portable

Download `power-tray-<version>-x64-portable.zip`, extract it anywhere, and run `power-tray.exe`. `Start with Windows` from the tray menu records the current location of the executable.

### Verify downloads

Each release includes `SHA256SUMS.txt`:

```powershell
Get-FileHash .\power-tray-<version>-x64-setup.exe -Algorithm SHA256
```

The hash must match the corresponding line in `SHA256SUMS.txt`.

Release binaries are currently not code-signed, so Windows SmartScreen can warn on first run. Verify the checksum before choosing **More info > Run anyway**.

## Usage

- Left click the tray icon to cycle plans.
- Right click for the plan list, autostart toggle, and exit.
- Windows 11 may place new tray icons in the overflow flyout; drag the icon onto the taskbar to pin it.
- Plan changes use `PowerSetActiveScheme`; `Start with Windows` writes `"<path to power-tray.exe>"` to `HKCU\Software\Microsoft\Windows\CurrentVersion\Run` under the value name `PowerTray`.
- Errors and panics are appended to `%LOCALAPPDATA%\power-tray\power-tray.log`.

This tool switches classic Windows power plans. Windows 11's separate "Power mode" overlay is not changed.

## Build from source

Requirements: Rust 1.92 or newer with the MSVC toolchain, Visual Studio Build Tools (Desktop development with C++), and the Windows SDK (`rc.exe` embeds the icon and version resource).

```powershell
cargo build --release
.\target\release\power-tray.exe
```

The executable is self-contained. `build.rs` embeds `assets/power-tray.ico` and Windows version metadata. Regenerate the icon after changing the renderer:

```powershell
cargo test export_app_icon -- --ignored
```

## Tests

```powershell
cargo test
cargo test -- --ignored
```

The ignored tests touch real system state and restore it:

- `power::tests::system_roundtrip` activates each installed standard power plan, verifies it through Win32, exercises the cycle order, and restores the original plan.
- `autostart::tests::system_roundtrip` writes the `PowerTray` Run value, verifies it, removes it, and restores any previous value.
- `icons::tests::export_app_icon` rewrites `assets/power-tray.ico`.

## Design

- Active-plan polling is one `PowerGetActiveScheme` call per second. Plan enumeration, friendly names, and autostart state are loaded at startup, when the menu opens, and when the active plan is not in the cached list.
- The menu is rebuilt from fresh state before every right-click, so check marks, renamed plans, and newly added or removed plans are always current.
- Hovering never wakes the event loop; clicks and the one-second active-plan poll are the only wakeups.
- Plan changes use `PowerSetActiveScheme` and `PowerGetActiveScheme` from `powrprof.dll`; no `powercfg` process is spawned.

## Release

See [CHANGELOG.md](CHANGELOG.md) for release notes and [RELEASING.md](RELEASING.md) for the release process. CI runs `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings`, `cargo test`, and `cargo build --release` on `windows-latest`.

## License

MIT. See [LICENSE](LICENSE).
