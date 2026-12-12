# Changelog

All notable changes to this project are documented here.
The format follows [Keep a Changelog](https://keepachangelog.com/en/1.1.0/) and the project uses [Semantic Versioning](https://semver.org/).

## [Unreleased]

## [0.5.0] - 2026-12-11

### Added

- **Toolbar** at the top of the window (pure HTML/CSS; hidden in the preview pane and when printing).
- **Find in document:** case- and accent-insensitive ("licitacao" finds "Licitação"), every match highlighted, current match in a stronger color, counter (`2/9`) and previous/next buttons. Matching runs in Rust and the page is re-rendered, so documents still run no script; tags, diagrams and formulas are never altered. <kbd>Ctrl</kbd>+<kbd>F</kbd> focuses the search box, <kbd>F3</kbd>/<kbd>Shift</kbd>+<kbd>F3</kbd> move between matches, <kbd>Esc</kbd> clears.
- **Export PDF:** a *Save as* dialog (named after the document, in its folder), then WebView2's `PrintToPdf` with backgrounds and without browser header/footer; the PDF opens when ready.
- **Print** button.

## [0.4.0] - 2026-12-11

### Added

- **Thumbnails in File Explorer:** with *Large icons*, every `.md` file shows its first page — title, headings, paragraphs, lists and task lists, tables, quotes, code blocks, formulas and Mermaid diagrams. Drawn in pure Rust by the new `mdview-thumb` crate ([fontdue], tiny-skia, [resvg]) with the system fonts, in a few milliseconds per file, and exposed as an `IThumbnailProvider` in `mdview_preview.dll`.
- **Content search (optional):** Windows Search can index the text of `.md` files (Windows' plain-text filter registered as `PersistentHandler`). Turn it on from the installer's last page, from the **Enable content search** button on the start page, or with `mdview --enable-search`; it asks for administrator permission once. `--disable-search` undoes it, and uninstalling cleans it up (asking for permission only if it was enabled).
- File Explorer is notified when associations change, so icons, previews and thumbnails refresh without signing out.
- `cargo run -p mdview-thumb --example thumb -- file.md out.png [height]` renders a thumbnail to PNG.

[fontdue]: https://crates.io/crates/fontdue
[resvg]: https://crates.io/crates/resvg

## [0.3.1] - 2026-12-11

### Fixed

- **Display math (`$$…$$`) fell apart in WebView2:** each symbol was stacked on its own line and fraction bars spanned the whole page. A CSS rule forced `display: block` on `<math>`, which turns off MathML layout in Chromium. Block formulas now keep the browser's native math layout, and are no longer wrapped in a `<div>` inside a paragraph (invalid HTML).

### Added

- `cargo run -p mdview-core --example math -- file.md` writes the full rendered page, to check output in any browser.

## [0.3.0] - 2026-12-11

Rich content, still with **no scripts**: every feature below is rendered in Rust before the page is shown, and the page's Content-Security-Policy keeps blocking all scripts.

### Added

- **Table of contents** sidebar built from the headings (levels 1–3), with a button to hide it. Hidden in the preview pane, in narrow windows and when printing.
- **Syntax highlighting** for code blocks in dozens of languages ([syntect]), with separate light and dark palettes and common aliases (`ts`, `sh`, `yml`, `toml`…).
- **Math:** `$…$` and `$$…$$` LaTeX formulas rendered as MathML ([pulldown-latex]). Currency such as `R$10 e R$20` or `US$5` is never treated as math.
- **Mermaid diagrams:** ` ```mermaid ` blocks rendered as SVG ([mermaid-rs-renderer]) in light and dark versions that follow the system theme. Diagrams that cannot be drawn fall back to their source code.
- Start page for everyday users: **Open file…** button, **Integrate with File Explorer** button (only when not yet integrated) and plain-language tips.

[syntect]: https://crates.io/crates/syntect
[pulldown-latex]: https://crates.io/crates/pulldown-latex
[mermaid-rs-renderer]: https://crates.io/crates/mermaid-rs-renderer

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

[Unreleased]: https://github.com/charlesmmorais/MdView/compare/v0.5.0...HEAD
[0.5.0]: https://github.com/charlesmmorais/MdView/compare/v0.4.0...v0.5.0
[0.4.0]: https://github.com/charlesmmorais/MdView/compare/v0.3.1...v0.4.0
[0.3.1]: https://github.com/charlesmmorais/MdView/compare/v0.3.0...v0.3.1
[0.3.0]: https://github.com/charlesmmorais/MdView/compare/v0.2.0...v0.3.0
[0.2.0]: https://github.com/charlesmmorais/MdView/compare/v0.1.0...v0.2.0
[0.1.0]: https://github.com/charlesmmorais/MdView/releases/tag/v0.1.0
