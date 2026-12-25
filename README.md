# lightcode

Ultra-fast native Windows code review, search, and Git desktop app written in Rust (`eframe` / `egui`).

## Features
- **Explorer** panel with collapsible folders, Git status badges, and native folder picker
- **Code Search** panel (respects `.gitignore`, case-sensitive & regex toggles, click to jump to line)
- **Source Control (Git)** panel: Staged / Changes / Untracked, Stage / Unstage / Discard, inline diff viewer, Commit, Push, Pull
- **Syntax-highlighted Code & Diff Viewer** with tabs, line numbers, and `Ctrl+F` in-file search
- **Quick Open (`Ctrl+P`)** fuzzy file finder
- **Integrated Terminal (`Ctrl+"` / `` Ctrl+` ``)** persistent PowerShell panel

## Build & Run
```powershell
cargo run --release
```
The compiled executable is placed at `target\release\lightcode.exe`.
