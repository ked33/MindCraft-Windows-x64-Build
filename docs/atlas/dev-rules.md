# Development Rules

- **Windows x64** — `.github/workflows/build-windows-x64.yml` runs the entire locked test suite for `x86_64-pc-windows-msvc` before building Release. The artifact contains `MindCraft.exe`, `SHA256SUMS.txt` and both license notices.
- **Test Command** — `cargo test --locked --manifest-path "app/Cargo.toml"` (all tests must pass without skipped assertions).
- **Release Check**: `cargo check --release --manifest-path "app/Cargo.toml"`.
- **Packaging**: `app/package.zsh` builds the macOS `.app` bundle.
- **UI & Theme Rules**:
  - Keep `ChromePalette`, `LibraryPalette`, `SettingsModal`, `canvas::FOCUS`, and `gantt` aligned on the Coral Red brand accent (`#D9464E` light / `#EB5E66` dark).
  - Do NOT alter `canvas::PALETTES` or `centralTopic` `#3949ab` workbook defaults, as `.xmind` document compatibility and layout tests depend on them.
  - Keep `SidePanel::left("search-navigation")` content inside a bounded child `UiBuilder::new().max_rect(rect)` with `clip_rect` so `resizable(true)` never drifts across frames.
  - Keep `doc-tabs` rendered strictly inside `Editor::update_workspace`'s `tab_bar` callback (below `editor-toolbar`) so macOS traffic lights (`x=20..74, y=15..29`) are never overlapped.
