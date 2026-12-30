<div align="center">

<img src="src-tauri/icons/128x128.png" width="84" alt="StackTray Logo" />

# StackTray

**The ultra-lightweight Rust system tray monitor for the AI coding era.**  
Untangle invisible `node.exe` / `python.exe` processes into **AI Agents, MCP servers, dev ports, and Docker containers** — and kill zombies in one click.

![License](https://img.shields.io/badge/license-MIT-emerald)
![Rust](https://img.shields.io/badge/rust-1.80%2B-orange)
![Tauri](https://img.shields.io/badge/tauri-v2-cyan)
[![Download](https://img.shields.io/github/v/release/OscarLP1/stack-tray?label=download&color=0a84ff)](https://github.com/OscarLP1/stack-tray/releases/latest)
![Platforms](https://img.shields.io/badge/platforms-Windows%20%7C%20macOS%20%7C%20Linux-blue)

<br />
<br />

<img src="docs/hero-preview.png" alt="StackTray — AI Agents & MCPs, Smart Dev Ports, and Live Docker Control" width="100%" />

</div>

---

## Why StackTray?

When coding with AI agents (Claude Code, OpenCode, Cursor, Codex, Ollama, LM Studio) and MCP servers, your Task Manager quickly turns into a wall of 15 identical `node.exe` and `python.exe` entries eating gigabytes of RAM and holding orphaned dev ports.

**StackTray** sits silently in your system tray (or menu bar) in a **3.75 MB native binary** and gives you an instant, Apple-inspired control panel:

| Metric | Typical Electron Monitor | StackTray (Rust + Tauri v2) |
| :--- | :--- | :--- |
| **Windows installer (NSIS `.exe`)** | ~85–140 MB | **1.41 MB** |
| **Standalone binary (Windows x64)** | ~140–220 MB | **3.75 MB** (LTO + stripped) |
| **Bundled browser engine** | Chromium (~120 MB) | **None** (uses OS WebView2 / WKWebView) |
| **Core engine** | JS / Node subprocesses | **Pure Rust** (`sysinfo` + native `listeners`) |
| **Full scan (AI + Ports + Docker)** | 1–3 s | **< 250 ms** |

### Highlights

- **AI Agents & MCP Translator** — Parses full process command lines to show real names (`playwright-mcp`, `postgres-mcp`, `codex-mcp`, `Claude Code`, `Ollama`, `OpenCode`) instead of generic `node.exe` / `uvx.exe`.
- **Orphaned Zombie MCP Reaper** — Automatically flags MCP servers whose parent editor/agent exited or idle duplicate instances, with a **1-click Clean Zombies** button showing exact reclaimable RAM.
- **Smart Dev Ports** — Native OS socket scanning (no slow `netstat` shells) that filters out OS/OEM noise and infers the real framework & project folder (`Next.js · landing-v2`, `Vite · dashboard`, `FastAPI · api`, `PostgreSQL`, `Chrome DevTools`), with 1-click **Open in Browser** or **Kill**.
- **Live Docker Control** — View running/stopped containers, mapped ports, and live CPU/RAM with 1-click **Start / Stop / Restart** (zero flashing terminal windows on Windows).
- **Liquid Glass Dark & Cupertino Light** — Handcrafted Apple-inspired Control Center UI with circular RAM ring gauge, inset grouped lists, filled squircle icons, and instant theme switching (`T` or header toggle).
- **5 Flexible Placement Modes** — Starts cleanly in **System Tray Only** mode by default, and lets you switch anytime (from the tray menu or app header) to **Bottom-Right Mini-Pill**, **Right Edge Slide-Over**, **Top Notch (Right)**, or **Top Notch (Center)** — remembered across restarts.
- **Keyboard-First** — Press `Alt+Shift+S` from anywhere, `/` to search, `1`/`2`/`3` to switch tabs, `T` to toggle Light/Dark, `R` to refresh, `Esc` to hide.

---

## Placement Modes

Switch anytime from the **System Tray right-click menu** or the **layout icon in the header** — StackTray remembers your preferred mode across restarts:

<img src="docs/placement-modes.png" alt="StackTray Placement Modes — System Tray, Bottom Mini-Pill, Right Slide-Over, and Top Dynamic Notch" width="100%" />

---

## Architecture

StackTray is structured as a clean **Cargo workspace** so the Rust monitoring engine is completely decoupled from the GUI and easily reusable for CLI/TUI tools:

```text
stack-tray/
├── crates/
│   └── stack-tray-core/   # Pure Rust monitoring engine (unit-tested, zero GUI deps)
│       ├── ai_detector.rs # AI agent, Local LLM, MCP command-line parser & zombie detector
│       ├── ports.rs       # Native OS TCP socket scanner + framework/project inference
│       ├── docker.rs      # Non-blocking Docker CLI probe & container actions
│       └── killer.rs      # Safe process/tree termination with system-PID guards
├── src-tauri/            # Tauri v2 desktop host (System Tray, global hotkey, IPC)
└── src/                  # React + TypeScript + Tailwind v4 tray popover UI
```

---

## Download

Grab the prebuilt native binary from [**GitHub Releases**](https://github.com/OscarLP1/stack-tray/releases/latest):

- **Windows (x64):** `StackTray_0.1.0_x64-setup.exe` (**1.41 MB** installer) or `StackTray-windows-x64-portable.exe` (**3.75 MB** standalone)
- **macOS (Apple Silicon / Intel):** `.dmg`
- **Linux (x64):** `.AppImage` / `.deb`

---

## Quick Start (Build from Source)

### Prerequisites
- [Rust](https://rustup.rs/) (stable)
- [Node.js](https://nodejs.org/) 20+
- Windows: Visual Studio C++ Build Tools & WebView2 (preinstalled on Windows 11)
- Linux: `libwebkit2gtk-4.1-dev libappindicator3-dev librsvg2-dev`

### Run locally

```bash
git clone https://github.com/OscarLP1/stack-tray.git
cd stack-tray
npm install
npm run tauri dev
```

### Run Rust core tests

```bash
cargo test --workspace
```

### Build optimized release binary

```bash
npm run tauri build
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
- [ ] Custom port/process watchlist & RAM spike alerts

---

## Contributing

Contributions, issues, and feature requests are welcome! Feel free to open a PR to add detection patterns for new AI coding agents, frameworks, or MCP runtimes in `crates/stack-tray-core/src/ai_detector.rs`.

## License

MIT © 2026 StackTray Contributors
