<div align="center">

<img src="assets/icon-256.png" width="112" alt="MdView icon">

# MdView

**A lightweight, fast and elegant Markdown viewer for Windows.**<br>
Double-click a `.md` file, or just select it in File Explorer, and read it beautifully formatted.<br>
Every document even gets a thumbnail of its first page, and Windows Search can find text inside it.

**English** · [Português](README.pt-BR.md)

[![CI](https://github.com/charlesmmorais/MdView/actions/workflows/ci.yml/badge.svg)](https://github.com/charlesmmorais/MdView/actions/workflows/ci.yml)
[![Release](https://img.shields.io/github/v/release/charlesmmorais/MdView?color=7c3aed&label=release)](https://github.com/charlesmmorais/MdView/releases/latest)
[![Downloads](https://img.shields.io/github/downloads/charlesmmorais/MdView/total?color=2563eb)](https://github.com/charlesmmorais/MdView/releases)
![Platform](https://img.shields.io/badge/Windows-10%20%7C%2011-0078D4?logo=windows)
![Rust](https://img.shields.io/badge/Rust-2024-dea584?logo=rust)
[![License: MIT](https://img.shields.io/badge/license-MIT-green)](LICENSE)

[**Download**](https://github.com/charlesmmorais/MdView/releases/latest) · [Features](#features) · [Install](#install) · [How it works](#how-it-works)

<br>

<img src="assets/screenshot-light-en.png" width="49%" alt="MdView in light theme">
<img src="assets/screenshot-dark-en.png" width="49%" alt="MdView in dark theme">

</div>

## Features

| | |
|---|---|
| 👁️ **Preview pane** | Select a `.md` file in File Explorer and see it rendered in the preview pane (<kbd>Alt</kbd>+<kbd>P</kbd>), with no window to open. |
| 🖼️ **Thumbnails** | In File Explorer (Large icons), each `.md` shows its own first page — title, headings, tables, code and even diagrams — so you recognize documents at a glance. |
| 🔎 **Content search** | Optional: lets the Start menu and File Explorer find words *inside* your `.md` files. |
| ⚡ **Instant** | A small native executable, no runtime, no bundled browser. It opens before you blink. |
| 🎨 **Elegant** | Segoe UI Variable and Cascadia Code typography, light or dark theme following Windows. |
| 🌍 **Speaks your language** | Interface in English, Portuguese or Spanish, following the Windows display language. |
| 📝 **GitHub Flavored Markdown** | Tables, task lists, footnotes, strikethrough, inline HTML and heading anchors. |
| 🔍 **Find & export** | A toolbar to search the document — ignoring case *and accents*, with every match highlighted and a counter — and to **export a PDF** or print, in one click. |
| 🧭 **Table of contents** | A sidebar built from the headings, with a button to hide it. Hidden in the preview pane and narrow windows. |
| 🌈 **Syntax highlighting** | Code blocks in dozens of languages, with light and dark palettes. |
| ∑ **Math** | `$…$` and `$$…$$` LaTeX formulas, drawn natively as MathML. Prices like `R$10` are never mistaken for math. |
| 📊 **Mermaid diagrams** | ` ```mermaid ` blocks (flowcharts, sequence, pie and more) turned into SVG that follows the theme. |
| 🔄 **Live reload** | Save in your editor and the window refreshes by itself. |
| 🖼️ **Relative paths** | Relative images and links work. Links to other `.md` files open in the same window. |
| 🖱️ **Drag and drop** | Drop another `.md` file onto the window to switch to it. |
| 🔒 **Safe** | No script ever runs in a document: everything, diagrams and math included, is rendered in Rust, and a strict Content-Security-Policy blocks the rest. External links open in your browser; links to local programs are ignored. |
| 🪶 **No admin rights** | File Explorer integration writes to `HKCU` only. |

### Keyboard shortcuts

| Key | Action |
|---|---|
| <kbd>Esc</kbd> · <kbd>Ctrl</kbd>+<kbd>W</kbd> | Close |
| <kbd>Ctrl</kbd>+<kbd>F</kbd> | Find in document (toolbar) |
| <kbd>F3</kbd> · <kbd>Shift</kbd>+<kbd>F3</kbd> | Next / previous match |
| <kbd>Esc</kbd> in the search box | Clear the search |
| <kbd>Ctrl</kbd>+<kbd>P</kbd> | Print |
| <kbd>Ctrl</kbd>+<kbd>+</kbd> / <kbd>−</kbd> / mouse wheel | Zoom |
| <kbd>F5</kbd> | Reload |

### Toolbar: find, export PDF, print

<p align="center"><img src="assets/toolbar-en.png" width="80%" alt="MdView toolbar searching for “price”: matches highlighted, counter at 2 of 5"></p>

The search runs in Rust: the page is rendered again with the matches highlighted, so documents still run no script. **Export PDF** uses WebView2's own PDF engine, keeps code and table backgrounds, leaves out browser headers and footers, and opens the file when it's ready.

### Thumbnails in File Explorer

<p align="center"><img src="assets/thumbnails.png" alt="Thumbnails drawn by MdView for three Markdown documents"></p>

Thumbnails are drawn in pure Rust (no browser engine), in a few milliseconds each, with the system fonts. Diagrams use the same SVG renderer as the viewer.

## Install

### Installer (recommended)

1. Download **`MdView-…-setup-x64.exe`** from [**Releases**](https://github.com/charlesmmorais/MdView/releases/latest) (`arm64` for Windows on ARM).
2. Run it and click **Next**. No admin rights needed.

That's it: `.md` files open with a double-click, the File Explorer preview pane (<kbd>Alt</kbd>+<kbd>P</kbd>) shows them formatted, thumbnails show each document's first page, and MdView appears in the Start menu. Uninstall it from **Settings → Apps** like any other app.

**Content search (optional):** tick *"Let Windows Search find text inside .md files"* on the installer's last page, or click **Enable content search** on MdView's start page. It asks for administrator permission once, because the Windows indexer only reads machine-wide settings.

> [!NOTE]
> If another app is already the default for `.md` files, Windows protects that choice. Right-click a `.md` file and choose **Open with → Choose another app → MdView → Always**.
> The preview pane works regardless of which app is the default.

> [!TIP]
> MdView is not code-signed yet, so SmartScreen may warn you the first time. Click **More info → Run anyway**. SHA-256 hashes for every release are in `SHA256SUMS.txt`.
>
> Windows asks for confirmation before previewing files **downloaded from the internet** (any file type). To skip it for your Markdown files, run `Get-ChildItem *.md | Unblock-File` in their folder.

**Requirement:** Microsoft Edge WebView2 Runtime, which ships with Windows 11 and current Windows 10 builds.

### Advanced

One PowerShell command, without the wizard:

```powershell
irm https://raw.githubusercontent.com/charlesmmorais/MdView/main/install.ps1 | iex
```

Or portable: extract `MdView-…-windows-x64.zip` to a permanent folder (keep `mdview.exe` and `mdview_preview.dll` together) and run `.\mdview.exe --register`.

### Uninstall

Installed with the installer: **Settings → Apps → MdView → Uninstall**. Installed with PowerShell or the `.zip`:

```powershell
& "$env:LOCALAPPDATA\Programs\MdView\mdview.exe" --unregister
Get-Process dllhost -EA SilentlyContinue | Where-Object { $_.Modules.FileName -like '*mdview_preview.dll' } | Stop-Process -Force   # releases the preview DLL
Remove-Item -Recurse "$env:LOCALAPPDATA\Programs\MdView", "$env:LOCALAPPDATA\MdView"
```

## Usage

```text
mdview <file.md>        open a file
mdview                  open an empty window (drop a .md file onto it)
mdview --register       integrate with File Explorer (open with + preview pane)
mdview --unregister     remove the integration
mdview --enable-search  let Windows Search index .md contents (asks for admin)
mdview --disable-search undo the above
                        (add --silent to skip the window)
```

To force a language, set `MDVIEW_LANG` to `en`, `pt-BR` or `es`.

## How it works

```text
file.md ──► pulldown-cmark ──► HTML + embedded CSS ──► WebView2 (wry)
              (GFM)                  │                      │
                                     │                      ├── window (tao)          mdview.exe
                                     │                      └── preview pane (COM)    mdview_preview.dll
                                     └── internal mdv:// protocol serves the .md
                                         and the files around it (images, links)
```

- **[pulldown-cmark]** turns GitHub Flavored Markdown into HTML. Headings get GitHub-style `id`s so `#section` links work, and also feed the table of contents.
- **Rich content without JavaScript:** [syntect] highlights code, [pulldown-latex] turns LaTeX into MathML and [mermaid-rs-renderer] draws Mermaid diagrams as SVG, all before the page is shown. The page itself runs no script at all.
- **[wry]** and **[tao]** open a native window backed by the system WebView2. No Electron, no bundled browser.
- **`mdview_preview.dll`** is a COM preview handler (`IPreviewHandler`, `IInitializeWithFile`) built with the [windows] crate. File Explorer loads it in a `dllhost.exe` COM surrogate, where its own UI thread hosts a child WebView2 with the same renderer.
- A **custom protocol** (`mdv://`) serves the rendered page and the document's relative files, with a CSP that blocks scripts.
- A **watcher thread** checks the file's modification time and reloads the page when it changes.
- **Thumbnails** come from `mdview-thumb`, which lays out the first page in pure Rust: text with [fontdue], shapes with tiny-skia and diagrams rasterized with [resvg]. The DLL exposes it as an `IThumbnailProvider` that File Explorer runs in an isolated process.
- **Content search** registers Windows' built-in plain-text filter (`PersistentHandler`) for `.md` in `HKLM`, so the indexer reads the files as text.
- **File Explorer integration** registers the `MdView.Markdown` ProgId, the preview handler and the thumbnail provider under `HKCU\Software\Classes`.

```text
src/                         mdview.exe: window, events, live reload
  register.rs                File Explorer integration (HKCU)
crates/mdview-core/          shared by the app and the preview
  render.rs · style.css      Markdown → HTML, TOC, code, math, diagrams, light/dark theme
  protocol.rs                mdv:// protocol
  i18n.rs                    English, Portuguese and Spanish
crates/mdview-thumb/         first-page thumbnails in pure Rust
crates/mdview-preview/       mdview_preview.dll: preview pane and thumbnail provider (COM)
```

## Building from source

Requires [Rust](https://rustup.rs) 1.85 or newer.

```powershell
git clone https://github.com/charlesmmorais/MdView
cd MdView
cargo build --workspace --release
# → target\release\mdview.exe and target\release\mdview_preview.dll
```

To publish a release, create a `vX.Y.Z` tag. The [`release.yml`](.github/workflows/release.yml) workflow builds x64 and ARM64 and publishes the release with notes from the [CHANGELOG](CHANGELOG.md).

## Roadmap

- [x] File Explorer preview pane (0.2)
- [x] Interface in multiple languages (0.2)
- [x] Installer for everyday users (0.2)
- [x] Syntax highlighting, table of contents, math and Mermaid diagrams, all without scripts (0.3)
- [x] File Explorer thumbnails and Windows Search content indexing (0.4)
- [ ] Compare two versions of a document with tracked changes (redline)
- [ ] Linux and macOS builds
- [ ] Code signing (no more SmartScreen warnings)
- [x] Toolbar with find in document, export to PDF and print (0.5)

Suggestions and contributions are welcome. See [CONTRIBUTING](CONTRIBUTING.md).

## License

[MIT](LICENSE) © 2026 Charles Morais Magalhães

MdView stands on great open-source work: [pulldown-cmark], [syntect], [pulldown-latex], [mermaid-rs-renderer], [fontdue] (MIT), [resvg] (Apache-2.0 / MIT) and [wry], [tao], [windows] (MIT / Apache-2.0).

[pulldown-cmark]: https://crates.io/crates/pulldown-cmark
[wry]: https://crates.io/crates/wry
[tao]: https://crates.io/crates/tao
[windows]: https://crates.io/crates/windows
[syntect]: https://crates.io/crates/syntect
[pulldown-latex]: https://crates.io/crates/pulldown-latex
[mermaid-rs-renderer]: https://crates.io/crates/mermaid-rs-renderer
[fontdue]: https://crates.io/crates/fontdue
[resvg]: https://crates.io/crates/resvg
