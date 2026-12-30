<div align="center">

<img src="src-tauri/icons/128x128.png" width="84" alt="StackTray Logo" />

# StackTray

**The ultra-lightweight Rust system tray monitor for the AI coding era.**  
Untangle invisible `node.exe` / `python.exe` processes into **AI Agents, MCP servers, dev ports, and Docker containers** — and kill zombies in one click.

![License](https://img.shields.io/badge/license-MIT-emerald)
![Rust](https://img.shields.io/badge/rust-1.80%2B-orange)
![Tauri](https://img.shields.io/badge/tauri-v2-cyan)
[![Download Windows Setup](https://img.shields.io/badge/Windows%20Setup%20GUI%20(.exe)-3.97%20MB-0a84ff)](https://github.com/OscarLP1/stack-tray/raw/main/releases/StackTray-Setup.exe)
[![Download Windows ZIP](https://img.shields.io/badge/Windows%20Portable%20ZIP-1.83%20MB-32d74b)](https://github.com/OscarLP1/stack-tray/raw/main/releases/StackTray-0.1.0-windows-x64.zip)
![Platforms](https://img.shields.io/badge/platforms-Windows%20%7C%20macOS%20%7C%20Linux-blue)

<br />
<br />

<img src="docs/hero-preview.png" alt="StackTray — AI Agents & MCPs, Smart Dev Ports, and Live Docker Control" width="100%" />

</div>

---

## Install & Download

Pick whichever method fits your workflow:

### 1. Direct Download (Windows — 1 Click)

| Download | Size | Description |
| :--- | :---: | :--- |
| [**`StackTray-Setup.exe`**](https://github.com/OscarLP1/stack-tray/raw/main/releases/StackTray-Setup.exe) | **3.97 MB** | **Interactive Apple-style Setup Wizard** — custom install folder, progress bar, silent background startup (`--background`), Start Menu/Desktop shortcuts, placement mode picker & Windows Uninstaller |
| [**`StackTray-windows-x64-portable.exe`**](https://github.com/OscarLP1/stack-tray/raw/main/releases/StackTray-windows-x64-portable.exe) | **3.97 MB** | Standalone portable `.exe` — double-click and run, zero install |
| [**`StackTray-0.1.0-windows-x64.zip`**](https://github.com/OscarLP1/stack-tray/raw/main/releases/StackTray-0.1.0-windows-x64.zip) | **1.83 MB** | Compressed portable archive containing `StackTray.exe` |
| [**GitHub Releases (Windows / macOS / Linux)**](https://github.com/OscarLP1/stack-tray/releases) | — | Automated builds for Windows, macOS (`.dmg`), and Linux (`.AppImage` / `.deb`) |

<p align="center">
  <img src="docs/setup-wizard.png" alt="StackTray Setup Wizard — Custom Location, Background Startup, and Live Progress Bar" width="96%" />
</p>

> All Windows binaries are verified clean with Windows Defender (`0 threats`) and verifiable via [`releases/SHA256SUMS.txt`](releases/SHA256SUMS.txt). Because StackTray is an independent open-source project without a paid Authenticode certificate yet, Windows SmartScreen may show *"Unknown publisher"* on first launch — click **More info → Run anyway** (or build from source below).

### 2. PowerShell One-Liner (Windows)

Downloads and launches the interactive **StackTray Setup Wizard** (or pass `-Silent` for unattended CLI installation):

```powershell
irm https://raw.githubusercontent.com/OscarLP1/stack-tray/main/scripts/install.ps1 | iex
```

### 3. Scoop (Windows)

```powershell
scoop install https://raw.githubusercontent.com/OscarLP1/stack-tray/main/packaging/scoop/stack-tray.json
```

### 4. macOS & Linux One-Liner

```bash
curl -fsSL https://raw.githubusercontent.com/OscarLP1/stack-tray/main/scripts/install.sh | sh
```

### 5. Build from Source (Rust + Node)

```bash
git clone https://github.com/OscarLP1/stack-tray.git
cd stack-tray
npm install
npm run tauri build
```

---

## Why StackTray?

When coding with AI agents (Claude Code, OpenCode, Cursor, Codex, Ollama, LM Studio) and MCP servers, your Task Manager quickly turns into a wall of 15 identical `node.exe` and `python.exe` entries eating gigabytes of RAM and holding orphaned dev ports.

**StackTray** sits silently in your system tray (or menu bar) in a **3.97 MB native binary** and gives you an instant, Apple-inspired control panel:

| Metric | Typical Electron Monitor | StackTray (Rust + Tauri v2) |
| :--- | :--- | :--- |
| **Compressed download (`.zip`)** | ~85–140 MB | **1.83 MB** |
| **GUI Setup Wizard / Standalone `.exe`** | ~140–220 MB | **3.97 MB** (LTO + stripped) |
| **Bundled browser engine** | Chromium (~120 MB) | **None** (uses OS WebView2 / WKWebView) |
| **Core engine** | JS / Node subprocesses | **Pure Rust** (`sysinfo` + native `listeners`) |
| **Full scan (AI + Ports + Docker)** | 1–3 s | **< 250 ms** |

### Highlights

- **AI Agents & MCP Translator** — Parses full process command lines to show real names (`playwright-mcp`, `postgres-mcp`, `codex-mcp`, `Claude Code`, `Ollama`, `OpenCode`) instead of generic `node.exe` / `uvx.exe`.
- **Orphaned Zombie MCP Reaper** — Automatically flags MCP servers whose parent editor/agent exited or idle duplicate instances, with a **1-click Sweep Now** button showing exact reclaimable RAM.
- **Smart Dev Ports** — Native OS socket scanning (no slow `netstat` shells) that filters out OS/OEM noise and infers the real framework & project folder (`Next.js · landing-v2`, `Vite · dashboard`, `FastAPI · api`, `PostgreSQL`, `Chrome DevTools`), with 1-click **Open in Browser** or **Stop**.
- **Live Docker Control** — View running/stopped containers, mapped ports, and live CPU/RAM with 1-click **Start / Stop / Restart** (zero flashing terminal windows on Windows).
- **Liquid Glass Dark & Cupertino Light** — Handcrafted Apple-inspired Control Center UI with circular RAM ring gauge, inset grouped lists, filled squircle icons, and instant theme switching (`T` or header toggle).
- **5 Flexible Placement Modes** — Starts cleanly in **System Tray Only** mode by default, and lets you switch anytime (from the tray menu or app header) to **Bottom-Right Mini-Pill**, **Right Edge Slide-Over**, **Top Notch (Right)**, or **Top Notch (Center)** — remembered across restarts.
- **Keyboard-First** — Press `Alt+Shift+S` from anywhere, `/` to search, `1`/`2`/`3` to switch tabs, `T` to toggle Light/Dark, `R` to refresh, `Esc` to hide.

---

## Placement Modes

Switch anytime from the **System Tray right-click menu** or the **layout icon in the header** — StackTray remembers your preferred mode across restarts:

<img src="docs/placement-modes.png" alt="StackTray Placement Modes — System Tray, Bottom Mini-Pill, Right Slide-Over, and Top Dynamic Notch" width="100%" />

---

## Project Structure

StackTray is structured as a clean **Cargo workspace** so the Rust monitoring engine is completely decoupled from the GUI and reusable for CLI/TUI tools:

```text
stack-tray/
├── crates/
│   └── stack-tray-core/       # Pure Rust monitoring engine (unit-tested, zero GUI deps)
│       ├── ai_detector.rs     # AI agent, Local LLM, MCP command-line parser & zombie detector
│       ├── ports.rs           # Native OS TCP socket scanner + framework/project inference
│       ├── docker.rs          # Non-blocking Docker CLI probe & container actions
│       └── killer.rs          # Safe process/tree termination with system-PID guards
├── src-tauri/                 # Tauri v2 desktop host (System Tray, placement modes, hotkeys, IPC)
├── src/                       # React + TypeScript + Tailwind v4 Liquid Glass & Cupertino Light UI
├── releases/                  # Verified prebuilt Windows binaries (.exe installer & portable) + SHA256SUMS
├── scripts/                   # 1-line installers for Windows (install.ps1) and macOS/Linux (install.sh)
├── packaging/                 # Package manager manifests (Scoop)
└── docs/                      # README hero & placement visuals
```

---

## Development

### Prerequisites
- [Rust](https://rustup.rs/) (stable)
- [Node.js](https://nodejs.org/) 20+
- Windows: Visual Studio C++ Build Tools & WebView2 (preinstalled on Windows 11)
- Linux: `libwebkit2gtk-4.1-dev libappindicator3-dev librsvg2-dev patchelf libxdo-dev libssl-dev`

```bash
npm install
npm run tauri dev          # Run live dev build
cargo test --workspace     # Run Rust unit tests
cargo clippy --workspace --all-targets -- -D warnings
```

---

## Keyboard Shortcuts

| Shortcut | Action |
| :--- | :--- |
| `Alt + Shift + S` | Toggle StackTray from anywhere |
| `/` | Focus instant search bar |
| `1` / `2` / `3` | Switch between **AI & MCP**, **Ports**, and **Docker** |
| `T` | Toggle **Liquid Glass Dark** / **Cupertino Light** theme |
| `R` | Force refresh snapshot |
| `Esc` | Clear filter or hide popover |

---

## Roadmap

- [ ] Standalone Rust CLI (`stack-tray ls`, `stack-tray clean`, `--json`) sharing `stack-tray-core`
- [ ] Optional MCP server mode so AI agents can inspect blocked ports cleanly
- [ ] Launch at OS login toggle (`tauri-plugin-autostart`)
- [ ] Homebrew Cask & Winget package manifests

---

## Contributing

Contributions, issues, and feature requests are welcome! Feel free to open a PR to add detection patterns for new AI coding agents, frameworks, or MCP runtimes in `crates/stack-tray-core/src/ai_detector.rs`.

## License

MIT © 2026 StackTray Contributors
