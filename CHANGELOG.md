# Changelog

All notable changes to this project are documented here.
The format follows [Keep a Changelog](https://keepachangelog.com/en/1.1.0/) and the project uses [Semantic Versioning](https://semver.org/).

## [Unreleased]

## [0.2.0] - 2026-12-11

### Added

- **File Explorer preview pane:** select a `.md` file and see it rendered without opening a window (`mdview_preview.dll`, a COM preview handler).
  It runs in its own `dllhost.exe` COM surrogate with a dedicated UI thread, so it never blocks File Explorer, and accepts files by stream, shell item or path.
  Diagnostics go to `preview.log` under `%LOCALAPPDATA%\MdView` (or `AppData\LocalLow\MdView`).
- **Multiple languages:** the interface follows the Windows display language (English, Portuguese, Spanish). `MDVIEW_LANG` forces a language.
- **Installer** (`MdView-…-setup-x64.exe` / `arm64`): a simple wizard in English, Portuguese or Spanish, per-user with no admin rights, Start menu shortcut, and uninstall from Settings → Apps.
- `--silent` for `--register` / `--unregister` (no window, exit code reports success).
- README in English and Portuguese.
- The installer detects the system language and stops `prevhost.exe` before updating the preview DLL.

### Changed

- The code is now a Cargo workspace: `mdview-core` (rendering, protocol, languages) is shared by the app and the preview.
- WebView2 data now lives in `%LOCALAPPDATA%\MdView`, so MdView also works when installed under `Program Files`.
- Release packages are a single `.zip` with `mdview.exe` and `mdview_preview.dll`, both with version metadata.
- GitHub Actions updated to their current major versions.

### Security

- External links open through `ShellExecuteW` and only for `http`, `https` and `mailto`: a document can no longer make MdView launch local files or arbitrary protocols.

### Fixed

- Malformed `%` sequences in a link no longer risk a crash.

## [0.1.0] - 2026-12-11

First public release. 🎉

### Added

- GitHub Flavored Markdown viewer (tables, task lists, footnotes, strikethrough, inline HTML).
- GitHub-style heading anchors.
- Light and dark theme following Windows, with print styles.
- Live reload when the file is saved.
- Relative images and links; links to other `.md` files open in the same window.
- Drag and drop `.md` files onto the window.
- External links open in the default browser.
- Document scripts blocked by Content-Security-Policy.
- File Explorer integration without admin rights: `--register` and `--unregister`.
- Icon and version metadata embedded in the executable.
- One-command installer (`install.ps1`) and x64 and ARM64 builds.

[Unreleased]: https://github.com/charlesmmorais/MdView/compare/v0.2.0...HEAD
[0.2.0]: https://github.com/charlesmmorais/MdView/compare/v0.1.0...v0.2.0
[0.1.0]: https://github.com/charlesmmorais/MdView/releases/tag/v0.1.0
