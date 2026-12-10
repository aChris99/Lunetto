# Application identifier (decided, permanent)

**`io.github.achris99.lunetto`**, set in `src-tauri/tauri.conf.json`. It follows the common convention for GitHub-hosted open-source applications
(`io.github.<account>.<name>`). Keep the GitHub account name in step with it if the project ever moves.

## What it controls
| Item | Location or effect |
|---|---|
| Settings (Windows) | `%APPDATA%\io.github.achris99.lunetto\config.json` (plus `config.json.bak`) |
| WebView2 profile data (Windows) | `%LOCALAPPDATA%\io.github.achris99.lunetto\EBWebView` |
| Settings (Linux) | `$XDG_CONFIG_HOME/io.github.achris99.lunetto/config.json`, normally `~/.config/io.github.achris99.lunetto/` |
| Installer identity | derived by Tauri's bundler from the identifier (MSI upgrade code and NSIS install registration, as far as I know); we configure nothing separately |
| Desktop integration | Linux desktop entry and package naming conventions, macOS bundle ID |

## Status of verification
- Linux settings path: observed in the runtime smoke test.
- Windows paths: follow Tauri's convention, **not yet observed on a real Windows machine** (checklist section G).
- Installer identity: not verified until a release build (`tauri build`) is run.

## Rule
Treat the identifier as permanent. Changing it after release makes installs look like a different application: settings are orphaned, upgrades install side by side, and the web profile starts empty.
The earlier placeholders (`dev.wplayer.app`, `dev.lunetto.player`) never shipped. A build made from an earlier revision may have left a folder with one of those names;
it can be deleted. No migration code exists or is needed.
