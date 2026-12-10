# Building on Windows 10 IoT Enterprise LTSC 2021 (21H2)

Primary target: Windows 10 IoT Enterprise LTSC 2021, version 21H2 (build 19044), x64.
Microsoft lists this edition as supported by WebView2, and serviced until 2032-01-13.

**What has been verified:** the Rust backend and frontend were compiled and tested on Linux only (Ubuntu 24.04, Rust 1.97.1, Tauri 2.13.0).
Nothing has been compiled on Windows yet. Your first build is the first Windows build.

## 1. Check the machine (PowerShell)
```powershell
Get-ComputerInfo | Select-Object WindowsProductName, WindowsVersion, OsBuildNumber
# expect: Windows 10 IoT Enterprise LTSC, 21H2, 19044.x

# WebView2 runtime version (either line may return a value; none means it is missing)
(Get-ItemProperty 'HKLM:\SOFTWARE\WOW6432Node\Microsoft\EdgeUpdate\Clients\{F3017226-FE2A-4295-8BDF-00C3A9A7E4C5}' -ErrorAction SilentlyContinue).pv
(Get-ItemProperty 'HKCU:\Software\Microsoft\EdgeUpdate\Clients\{F3017226-FE2A-4295-8BDF-00C3A9A7E4C5}' -ErrorAction SilentlyContinue).pv
```
If both are empty, install the **Evergreen Standalone Installer (x64)** from Microsoft's WebView2 page (an offline installer).

## 2. Install the toolchain (once)
1. **Visual Studio Build Tools 2022**: workload "Desktop development with C++" (MSVC and a Windows SDK).
2. **Rust** via `rustup-init.exe` (default host `x86_64-pc-windows-msvc`). The project pins Rust **1.97.1** in `rust-toolchain.toml`;
   the minimum the locked dependencies need is **1.92**. rustup downloads the pinned version automatically the first time you build inside the project,
   so that first build needs internet access.
3. **Node.js** 20.19 or newer (`.nvmrc` says 22).

Open a **new** terminal and confirm: `rustc --version`, `cargo --version`, `node --version`, `npm --version`.

## 3. Reproducible build
Both lockfiles are part of the project: `package-lock.json` and `src-tauri\Cargo.lock`. Do not delete them.
```powershell
cd path\to\lunetto
npm ci                                  # installs exactly what package-lock.json says (not "npm install")
npm run build                           # typecheck + frontend build (the Rust build embeds ..\dist)

cd src-tauri
cargo test --locked                     # fails instead of changing Cargo.lock; expect 15 passed on Windows (14 on Linux)
cd ..

npm run tauri dev                       # development run (first Rust build takes several minutes)
npm run tauri build                     # release build and installers
```
`--locked` makes Cargo refuse to touch `Cargo.lock`. `tauri build` uses the lockfile as well; it only changes it if `Cargo.toml` is edited.

Outputs after `tauri build`:
- Portable executable: `src-tauri\target\release\lunetto.exe` (needs only the WebView2 runtime)
- Installers: `src-tauri\target\release\bundle\nsis\*.exe` and `...\bundle\msi\*.msi`

## 4. Troubleshooting
| Symptom | Fix |
|---|---|
| `npm.ps1 cannot be loaded because running scripts is disabled` | Use `cmd.exe`, or `Set-ExecutionPolicy -Scope CurrentUser RemoteSigned` |
| `link.exe not found` / MSVC errors | Install the C++ workload in Build Tools, open a new terminal |
| rustup tries to download a toolchain and fails | No internet: install Rust 1.97.1 (or newer than 1.92) once on a connected machine, or edit the channel in `rust-toolchain.toml` |
| `frontendDist ... doesn't exist` | Run `npm run build` first |
| `Port 1420 is already in use` | Close the other dev server; the port is fixed on purpose |
| Blank or white windows | WebView2 runtime missing or broken: repeat step 1 |
| SmartScreen / Defender warns about the installer or exe | Expected for unsigned builds; use "Run anyway" on your own machine |
| A Rust compile error | Send me the exact text. The same code compiled cleanly on Linux, so it would be Windows-specific |

## 5. Where data goes
- Settings: `%APPDATA%\io.github.achris99.lunetto\config.json`, plus `config.json.bak` (previous save). Delete both to reset the layout.
  The folder name is the application identifier, `io.github.achris99.lunetto` (see `IDENTIFIER.md`).
- WebView2 profile data: `%LOCALAPPDATA%\io.github.achris99.lunetto\EBWebView`
