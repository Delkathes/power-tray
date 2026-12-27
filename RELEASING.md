# Releasing

Releases are built and published by [`.github/workflows/release.yml`](.github/workflows/release.yml) on `windows-latest`.

## Assets

Each release contains:

- `power-tray-<version>-x64-setup.exe` - per-user Inno Setup installer.
- `power-tray-<version>-x64-portable.zip` - `power-tray.exe`, `README.md`, `LICENSE`.
- `SHA256SUMS.txt` - SHA-256 hashes of both files above.

## Cutting a release

1. Update `version` in `Cargo.toml` and refresh `Cargo.lock` with `cargo check`.
2. Move the entries in `CHANGELOG.md` from Unreleased into the new version section with the release date.
3. Run `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings`, `cargo test`, and `cargo build --release`.
4. Commit, push `main`, and wait for the CI workflow to pass.
5. Tag and push:

   ```powershell
   git tag -a v0.1.0 -m "v0.1.0"
   git push origin v0.1.0
   ```

6. The Release workflow verifies that the tag equals `v<Cargo.toml version>`, runs the checks, builds the executable, portable archive, installer, and checksums, uploads them as a workflow artifact, and creates the GitHub release with generated notes.
7. Download the published assets, verify `SHA256SUMS.txt`, and run an install, upgrade, and uninstall smoke test.

## Dry run

Run the Release workflow manually from the Actions tab (`workflow_dispatch`). It builds and uploads the same assets as a workflow artifact without creating a release or requiring a tag. Use this to validate installer or packaging changes before tagging.

The installer can also be built locally when Inno Setup 6.3 or newer is installed:

```powershell
cargo build --release
& "${env:ProgramFiles(x86)}\Inno Setup 6\ISCC.exe" "/DAppVersion=0.1.0" "installer\power-tray.iss"
```

Outputs go to `dist/`.

## Installer notes

- The installer is per-user (`PrivilegesRequired=lowest`) and installs to `%LOCALAPPDATA%\Programs\Power Tray`; it never requests elevation.
- `PrepareToInstall` terminates a running `power-tray.exe` before replacing files. The app is stateless, so this is safe.
- The uninstaller stops the app, removes the Run value even if autostart was later enabled from the tray menu, and removes installed files and shortcuts.
- The autostart task writes the same `PowerTray` Run value that the tray menu manages.

## Code signing

Current builds are unsigned. To sign a release:

1. Obtain a certificate from Azure Trusted Signing, SignPath Foundation, or a traditional OV/EV certificate authority.
2. Sign `target\release\power-tray.exe` before packaging and `dist\power-tray-<version>-x64-setup.exe` after Inno Setup compiles, using SHA-256 and RFC 3161 timestamping.
3. Generate `SHA256SUMS.txt` after signing.
4. Remove the unsigned-build notice from `README.md`.

Signing the executable and the installer with the same identity builds SmartScreen reputation; EV certificates establish reputation immediately.

## Package managers

After the first GitHub release, `power-tray` can be submitted to winget using the installer asset (`InstallerType: inno`, `Scope: user`, `UpgradeBehavior: install`, versioned installer URL, and the SHA-256 from `SHA256SUMS.txt`). A Scoop manifest can point at the portable archive.
