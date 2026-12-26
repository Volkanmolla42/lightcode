<div align="center">
  <img src="assets/icon.png" alt="lightcode logo" width="112" />
  <h1>lightcode</h1>
  <p><strong>A 4.2 MB native Rust code review, search &amp; Git companion for Windows.</strong></p>
  <p>Built for developers who write code with AI agents (Antigravity, Claude Code, Codex, Cursor) and want an instant, zero-bloat tool to review diffs, search, run dev servers, and push to Git.</p>

  <p>
    <a href="https://github.com/Volkanmolla42/lightcode/releases/latest">
      <img src="https://img.shields.io/github/v/release/Volkanmolla42/lightcode?style=flat-square&color=0078D4" alt="Latest Release" />
    </a>
    <img src="https://img.shields.io/badge/portable-4.20%20MB-2ea043?style=flat-square" alt="Portable 4.20 MB" />
    <img src="https://img.shields.io/badge/installer-3.78%20MB-0078D4?style=flat-square" alt="Installer 3.78 MB" />
    <img src="https://img.shields.io/badge/platform-Windows%2010%2F11-181818?style=flat-square" alt="Windows" />
    <img src="https://img.shields.io/badge/written%20in-Rust-DEA584?style=flat-square" alt="Rust" />
  </p>

  <p>
    <a href="https://github.com/Volkanmolla42/lightcode/releases/download/v0.2.0/lightcode-setup.exe"><strong>Download Installer (3.78 MB)</strong></a>
    &nbsp;&middot;&nbsp;
    <a href="https://github.com/Volkanmolla42/lightcode/releases/download/v0.2.0/lightcode-portable.exe"><strong>Download Portable (4.20 MB)</strong></a>
    &nbsp;&middot;&nbsp;
    <a href="https://github.com/Volkanmolla42/lightcode/releases">All Releases</a>
  </p>
</div>

---

## Why lightcode?

If you already generate code in an AI agent or CLI, opening a heavy Electron IDE just to inspect changed files, check a TypeScript type, run `pnpm dev`, and commit to Git wastes seconds and hundreds of megabytes of RAM.

**lightcode** cuts out everything you don't use (extensions marketplace, debuggers, telemetry, bloat) and keeps the exact core loop—compiled to a single native binary in Rust (`eframe` / `egui`).

| | VS Code | lightcode |
|---|---|---|
| **Runtime** | Electron + Chromium + Node | **Native Rust binary** |
| **Portable Size** | ~100+ MB installer / 300+ MB installed | **4.20 MB portable / 3.78 MB installer** |
| **Idle CPU** | Background processes & extensions | **Event-driven (~0% idle)** |
| **Startup** | Multi-second | **Instant** |
| **Core Focus** | Full general-purpose IDE | **Explorer, Search, Diff/Review, Git, TS Server, Terminal** |

---

## Features

- **Live File Watcher (Auto-Reload)** — Powered by `notify`. When an AI agent creates, edits, or deletes files on disk, clean open tabs, diff views, Explorer, and Source Control update automatically (never overwrites unsaved edits).
- **VS Code Dark Modern Editor** — Always-editable syntax highlighting (`syntect`), **bracket pair colorization**, indent guides, active line highlight, Consolas typography, word wrap (`Alt+Z`), and persistent open tabs across restarts.
- **In-File Find & Replace (`Ctrl+F` / `Ctrl+H`)** — Match counter (`3/12`), case-sensitive toggle, `Enter`/`Shift+Enter` navigation, single & replace-all.
- **Side-by-Side Diff Viewer** — Full-file context (`-U99999`), cached syntax highlighting in both panes, inline word-level change highlights, diagonal hatch padding, overview ruler ticks, **`↑/↓` change jump buttons**, and a **multi-file switcher dropdown** (plus `Unified` toggle).
- **Source Control (Git) & Graph** — Staged / Changes / Untracked sections, hover Stage/Unstage/Discard icons, smart Commit / Commit & Push / Sync, interactive commit **Graph** timeline, and a clickable **Status Bar branch switcher & creator**.
- **Code Search (`Ctrl+Shift+F`)** — Respects `.gitignore`, case-sensitive, whole-word, regex, collapsible Replace + Preserve Case, Include/Exclude globs, and grouped collapsible results.
- **Explorer** — VS Code-inspired file & folder icons (`package.json`, `tsconfig.json`, `next.config.ts`, `biome.json`, `pnpm-lock.yaml`, `.gitignore`, etc.), New File/Folder, Rename, Delete, Refresh, Collapse All, right-click context menu, and drag-and-drop file/folder opening.
- **TypeScript Language Server (`tsserver`)** — Live unsaved diagnostics, gutter error/warning markers, clickable **Problems** panel, hover type signatures (`quickinfo`), `Ctrl+Click` Go to Definition, and `Shift+F12` Find All References.
- **Multiple Terminal Tabs (`Ctrl+"` / `` Ctrl+` ``)** — Run `pnpm dev` in `pwsh 1` while running tests or git commands in `pwsh 2`. Full ANSI color support, UTF-8, live CWD prompt, command history (`↑/↓`), `Stop` button, and resizable height.
- **Quick Open (`Ctrl+P`)** — Instant fuzzy file finder.
- **Tab Bar Actions** — `←` / `→` navigation history (`Alt+Left` / `Alt+Right`), middle-click close, right-click menu, and `⋯` (`Close All`, `Close Saved`, `Close Others`).

---

## Keyboard Shortcuts

| Action | Shortcut |
|---|---|
| Quick Open file | `Ctrl + P` |
| In-file Find / Replace | `Ctrl + F` / `Ctrl + H` |
| Project Code Search | `Ctrl + Shift + F` |
| Explorer / Source Control | `Ctrl + Shift + E` / `Ctrl + Shift + G` |
| Toggle Terminal | `Ctrl + "` or `` Ctrl + ` `` |
| Toggle Sidebar | `Ctrl + B` |
| Save Active File | `Ctrl + S` |
| Close Tab / Close All | `Ctrl + W` / `Ctrl + Shift + W` |
| Go Back / Forward | `Alt + Left` / `Alt + Right` |
| Toggle Word Wrap | `Alt + Z` |
| Go to Definition (TS) | `Ctrl + Click` |
| Find All References (TS) | `Shift + F12` |

---

## Download & Windows SmartScreen Note

Download either build from the [v0.2.0 Release](https://github.com/Volkanmolla42/lightcode/releases/tag/v0.2.0):
- **`lightcode-setup.exe`** (3.78 MB) — Installs per-user with Desktop & Start Menu shortcuts (optional folder right-click menu: *"Open with lightcode"*).
- **`lightcode-portable.exe`** (4.20 MB) — Single standalone executable, no installation required.

> **Note on Windows SmartScreen:** Release binaries are currently unsigned (no paid code-signing certificate). If Windows shows *"Windows protected your PC"*, click **More info → Run anyway** — or audit and build it yourself from source below.

---

## Build from Source

Requires Rust (`cargo` / `rustc`) and Visual Studio C++ Build Tools on Windows.

```powershell
git clone https://github.com/Volkanmolla42/lightcode.git
cd lightcode
cargo test
cargo build --release
```

The optimized binary is generated at `target\release\lightcode.exe`.  
To package the installer (requires [Inno Setup 6](https://jrsoftware.org/isinfo.php)):

```powershell
.\build-installer.ps1
```

---

## Architecture

```text
src/
├── main.rs            # Entry point, window icon, eframe launcher
├── app.rs             # App state, actions, shortcuts, watcher & TS sync
├── model.rs           # Shared domain types
├── state.rs           # Persistence (%APPDATA%\lightcode\state.json)
├── theme.rs           # VS Code Dark Modern palette & native fonts
├── worker.rs          # Non-blocking background thread for Git/Search/Index
├── services/
│   ├── fs.rs          # File tree, fuzzy finder, search & replace
│   ├── git.rs         # Status, log, full-file diff, branches, push/pull
│   ├── syntax.rs      # Cached syntect highlighting + bracket colors
│   ├── terminal.rs    # Event-driven PowerShell sessions + ANSI parser
│   ├── tsserver.rs    # Non-blocking TypeScript Language Server client
│   └── watcher.rs     # Debounced live file system watcher (notify)
└── ui/                # Activity Bar, Explorer, Search, Source Control,
                       # Editor, Quick Open, Terminal/Problems/References,
                       # Status Bar, Icons, Widgets
```

## License

Open source — feel free to use, fork, and adapt.
