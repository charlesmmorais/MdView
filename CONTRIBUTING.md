# Contributing to MdView

Thanks for your interest! Contributions in English or Portuguese are welcome.

1. Open an [issue](https://github.com/charlesmmorais/MdView/issues) describing the bug or idea before large changes.
2. Fork the repository and create a branch from `main`.
3. Before opening a pull request, run:

   ```powershell
   cargo fmt --all
   cargo clippy --workspace --all-targets -- -D warnings
   cargo test --workspace
   ```

4. Add your change to the **[Unreleased]** section of the [CHANGELOG](CHANGELOG.md).

### Translations

Interface text lives in [`crates/mdview-core/src/i18n.rs`](crates/mdview-core/src/i18n.rs). To add a language, add a `Lang` variant, its `Strings` table and the language tag in `from_tag`.

### Testing the preview pane

The preview handler runs inside a `dllhost.exe` COM surrogate and logs to `%LOCALAPPDATA%\MdView\preview.log`. After rebuilding `mdview_preview.dll`, stop the `dllhost.exe` that has it loaded so File Explorer loads the new version:

```powershell
Get-Process dllhost | Where-Object { $_.Modules.FileName -like '*mdview_preview.dll' } | Stop-Process -Force
```

Project principles: **simple, efficient and elegant**. Prefer few dependencies, a small binary and no required configuration.
