<div align="center">

<img src="https://raw.githubusercontent.com/Twarga/linux-ricer/master/docs/banner.svg" alt="Linux Ricer — describe a Linux desktop, get a real bootable VM" width="100%">

<br>
<br>

[![Release](https://img.shields.io/github/v/release/Twarga/linux-ricer?style=for-the-badge&color=22c55e&labelColor=0a0e14)](https://github.com/Twarga/linux-ricer/releases)
[![License](https://img.shields.io/badge/license-MIT-3b82f6?style=for-the-badge&labelColor=0a0e14)](LICENSE)
[![Rust](https://img.shields.io/badge/Rust-2021-e43717?style=for-the-badge&logo=rust&logoColor=white&labelColor=0a0e14)](https://www.rust-lang.org)
[![Tauri](https://img.shields.io/badge/Tauri-v2-24c8db?style=for-the-badge&logo=tauri&logoColor=white&labelColor=0a0e14)](https://tauri.app)
[![React](https://img.shields.io/badge/React-18-61dafb?style=for-the-badge&logo=react&logoColor=white&labelColor=0a0e14)](https://react.dev)

**[Features](#features)** · **[Quick Start](#quick-start)** · **[Architecture](#architecture)** · **[Development](#development)**

</div>

---

## What is this?

Linux Ricer is a desktop application that turns natural-language descriptions into real Linux desktops. Tell it what you want — *"dark green i3 theme with kitty terminal, rofi launcher, and polybar"* — and it:

1. **Creates a VM** using QEMU/KVM (via the [yeast](https://github.com/Twarga/yeast) engine)
2. **Writes the dotfiles** (i3/sway config, kitty, rofi, polybar, GTK themes, wallpapers...)
3. **Boots the desktop** and shows it live in a VNC preview panel
4. **Exports** the result as dotfiles, a yeast template, or a full ISO

The AI agent has 9 specialized tools and runs in a loop until the desktop matches your description.

## Features

- **AI-powered ricing** — describe a desktop, get real config files
- **Live VNC preview** — watch the VM desktop as it builds
- **VS Code-style sidebar** — Studio, VM control, and Settings views
- **VM control panel** — start, stop, restart, screenshot, snapshot/restore
- **Model selection** — pick from available models in the chat composer
- **Conversation memory** — the AI remembers earlier turns in your session
- **System prompt / persona** — customize the AI's behavior per-session
- **7 provider presets** — OpenAI, Anthropic, DeepSeek, Kimi, GLM, Zen (free), Ollama (local)
- **Export anywhere** — dotfiles, yeast template, or bootable ISO

## Quick Start

### Prerequisites

| Tool | Version | Why |
|------|---------|-----|
| **Rust** | 1.75+ | Backend + CLI |
| **Node.js** | 18+ | Frontend build |
| **Go** | 1.21+ | Build the yeast VM engine |
| **QEMU/KVM** | any | Run virtual machines |
| **webkit2gtk** | 4.0/4.1 | Tauri webview (Linux) |

### Install

```bash
# Clone both repos side by side
git clone https://github.com/Twarga/linux-ricer.git
git clone https://github.com/Twarga/yeast.git

# Run the installer (installs system deps + builds everything)
cd linux-ricer
./install.sh

# Or do it manually
cd ../yeast && go build -o yeast ./cmd/yeast
cd ../linux-ricer/app && npm install
```

### Run

```bash
# Launch the desktop app (recommended)
./run.sh

# Other modes
./run.sh test          # Quick AI connectivity check
./run.sh chat "..."    # Headless agent loop in terminal
./run.sh build         # Build distributable bundle (AppImage/deb)
./run.sh doctor        # Check prerequisites
```

### API Key

Linux Ricer ships with the **Zen** provider pre-configured (free tier, no key required for basic use). To use other providers:

1. Launch the app → click the **gear icon** → Settings
2. Select your provider and paste your API key
3. Or set it via environment: `export LINUX_RICER_API_KEY=sk-...`

## Architecture

```
linux-ricer/
├── src/                    # Rust core library
│   ├── llm/                # LLM provider, agent loop, 9 tools
│   ├── settings/           # Config + provider presets
│   ├── project.rs          # Shared project scaffolding
│   └── main.rs             # CLI binary
├── app/                    # Tauri desktop app
│   ├── src/                # React frontend
│   │   ├── components/     # UI components
│   │   │   ├── Sidebar.tsx
│   │   │   ├── ChatPanel.tsx
│   │   │   ├── chat/Composer.tsx
│   │   │   ├── views/StudioView.tsx
│   │   │   ├── views/VmView.tsx
│   │   │   └── views/SettingsView.tsx
│   │   └── lib/bridge.ts   # Tauri IPC wrappers
│   └── src-tauri/          # Rust backend (IPC commands)
├── run.sh                  # One-command launcher
├── install.sh              # System dependency installer
└── tests/                  # Integration tests
```

### How it works

```
User prompt
    ↓
┌─► LLM (messages + 9 tools)
│       ↓
│   tool_calls? ──yes──► execute tools ──► append results ──┐
│       │                                                    │
│      no                                                    │
│       ↓                                                    │
│   final answer ◄───────────────────────────────────────────┘
└────────────────────────────────────────────────────────────
```

The agent loop sends the conversation + tool definitions to the LLM. When the LLM calls a tool (create project, write dotfiles, start VM, take screenshot...), the tool executes and the result feeds back into the next iteration. This continues until the LLM returns a final text answer.

### The 9 AI Tools

| Tool | What it does |
|------|-------------|
| `create_project` | Scaffold a new yeast project with valid config |
| `generate_ricespec` | Generate a structured rice specification |
| `write_dotfiles` | Write config files into the project |
| `start_preview` | Boot the VM and start the VNC display |
| `validate_rice` | Check the desktop config for errors |
| `take_screenshot` | Capture the live desktop as PNG |
| `export_dotfiles` | Export dotfiles to a directory |
| `export_template` | Export as a reusable yeast template |
| `export_iso` | Build a bootable ISO image |

## Development

```bash
# Run the dev server (hot-reload frontend + Rust backend)
./run.sh

# Run Rust tests
cargo test

# TypeScript check
cd app && npx tsc --noEmit

# Build production bundle
./run.sh build
```

## Tech Stack

- **Frontend**: React 18 + TypeScript + Vite
- **Desktop**: Tauri v2 (Rust backend, WebKitGTK webview)
- **AI**: OpenAI-compatible API (works with any provider)
- **VM**: QEMU/KVM via the [yeast](https://github.com/Twarga/yeast) engine
- **VNC**: noVNC over WebSocket bridge
- **Design**: Dark theme, Inter + JetBrains Mono, VS Code-style layout

## License

MIT — see [LICENSE](LICENSE).

---

<div align="center">
<sub>Built with Rust, React, and a lot of dotfiles.</sub>
</div>
