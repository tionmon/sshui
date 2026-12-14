# SSHUI

[简体中文](./README-zh.md)

[![Release](https://img.shields.io/github/v/release/tionmon/sshui?style=flat-square)](https://github.com/tionmon/sshui/releases)
[![License](https://img.shields.io/badge/license-Apache--2.0-blue?style=flat-square)](./LICENSE)
[![Platform](https://img.shields.io/badge/platform-Windows%20%7C%20macOS%20%7C%20Linux-lightgrey?style=flat-square)](#platform-support)

**SSHUI** is a lightweight, native cross-platform desktop workbench for **local developer configuration and environment management**, built with **Tauri 2, Rust, and React**.

Starting from SSH host and key management, SSHUI has grown into an all-in-one local control center covering **SSH config, system hosts schemes, unified proxy profiles, a visual sing-box config editor, AI coding agents (Codex CLI & Claude Code), package-manager & language toolchain mirrors, plus Windows environment variables and WSL settings**—with one-click switching right from the system tray.

---

## Design Principles

- **Native configs, zero lock-in**: Reads and writes standard local files directly (`~/.ssh/config`, system `hosts`, `~/.npmrc`, `~/.cargo/config.toml`, `~/.codex/config.toml`, `~/.claude/settings.json`, `sing-box` `config.json`, etc.) while preserving comments, key ordering, and formatting wherever possible.
- **Modular & non-intrusive**: Keeps the sidebar clean by default; enable only the extra tools you use under **Settings → Advanced**. Tool availability is detected passively via `PATH` and known install locations—uninstalled tools are never read or launched.
- **Safe, reversible edits**: Automatically creates timestamped snapshots or `.sshui-bak` backups before modifying critical files; elevates privileges only when writing the system `hosts` file (UAC / macOS prompt / `pkexec`); reviews `sing-box` changes with a live diff and `sing-box check` before saving.
- **Single-instance & system tray quick switching**: Closing the window minimizes to the tray (and auto-hides the macOS Dock icon); launching SSHUI again focuses the existing window without creating duplicate tray icons. Switch **Hosts schemes**, **Proxy profiles**, and **Claude Code / Codex API profiles** in one click from the tray.

---

## Features

### 1. SSH & System Hosts (Core · Enabled by Default)

- **SSH Hosts Manager**: Visually add, edit, **duplicate**, search, and delete `~/.ssh/config` entries—supporting both **key-based and keyless/password authentication**, `ProxyJump`, SOCKS5 or custom `ProxyCommand`, keepalive/timeouts/compression, `IdentitiesOnly`, `ForwardAgent`, legacy RSA compatibility, port forwarding (`-L` / `-R` / `-D`), and custom directives.
- **Raw Config Editor**: Edit `~/.ssh/config` directly with locally bundled Monaco Editor syntax highlighting, `Ctrl+S` save shortcut, validation, and reset.
- **SSH Key Management**: Scan keys in `~/.ssh/` and `~/.ssh-at/creds/`; generate `Ed25519`, `RSA` (2048/4096), or `ECDSA` key pairs; inspect SHA-256 fingerprints, copy public keys in one click, and delete with confirmation.
- **Automatic Backups & Restore**: Timestamped backups before every save or restore (keeps 10 by default, configurable in Settings), with one-click restore.
- **System Hosts Schemes**: Syntax-highlighted system `hosts` editor with multiple named schemes (e.g., Dev, Staging, Adblock); switches via on-demand elevation, automatically backs up the previous `hosts` file, flushes the DNS cache, flags external edits, and syncs with the system tray.

### 2. Unified Proxy Profiles (Enabled by Default)

- Save multiple proxy profiles (`http`, `https`, `socks5`, `socks5h`, plus `no_proxy`) alongside a built-in **`Direct (no proxy)`** mode, with built-in latency testing.
- **One-click sync across up to 7 targets** (selectable individually, with live match indicators):
  - Cross-platform: `git` (global proxy), `npm` (`~/.npmrc`), `pip` (`pip.ini` / `pip.conf`), `Cargo` (`~/.cargo/config.toml`), and `Claude Code` (`~/.claude/settings.json`).
  - Windows-only: User environment variables (`HTTP_PROXY` / `HTTPS_PROXY` / `NO_PROXY`) and Windows system proxy (WinINet).
- Automatically appears in the system tray menu once you create your first custom profile.

### 3. Visual sing-box Config Editor (Settings → Advanced)

Edit any `sing-box` `config.json` safely without hand-writing JSON:

- **Nodes**: Structured forms for 15 protocols (`shadowsocks`, `vmess`, `vless`, `trojan`, `hysteria2`, `tuic`, `anytls`, `hysteria`, `shadowtls`, `socks`, `http`, `ssh`, `wireguard`, plus built-in `direct` / `block`), with TLS / Reality / uTLS fingerprints and `ws` / `grpc` / `http` / `httpupgrade` / `quic` transports. Unknown protocols and extra fields are preserved intact.
- **Offline Import**: Paste share links (`ss://`, `vmess://`, `vless://`, `trojan://`, `hysteria2://` / `hy2://`, `tuic://`, `anytls://`, `socks*://`, `wireguard://`), Base64 subscription text, or JSON snippets, with fingerprint deduplication and automatic group assignment.
- **Relay Chains, Hide & Disable**: Visual `detour` chain preview with loop prevention and "duplicate through a relay"; **hide** nodes (remove from all groups while remembering original groups) or **disable** nodes (move out of `config.json` into SSHUI sidecar metadata so they can be restored anytime).
- **Groups, Rule Sets & Routing Rules**: Manage `selector` / `urltest` groups with regex member filtering; edit rules with 17 matchers, sing-box 1.11+ actions (`route`, `reject`, `hijack-dns`, `sniff`, `resolve`), 5 quick-add rules, and 18 SagerNet rule-set presets (automatically reusing existing mirror prefixes and multi-tag `{tag}` templates).
- **Safe Save Pipeline**: Renames and deletes cascade across all references with impact previews; live static validation; 100-step undo/redo (`Ctrl+Z` / `Ctrl+Y`); format-preserving writes that only touch modified parts of the file; pre-save **Monaco Diff review**, local `sing-box check` validation, external-edit conflict detection, and `.sshui-bak` backups.

> **Scope note**: SSHUI is a `sing-box` configuration editor and validator (`sing-box check`). It does not launch or manage a running `sing-box` core process, and does not fetch remote subscription URLs over HTTP(S).

### 4. AI Coding Agents (Settings → Advanced)

Dedicated management for both **Codex CLI** and **Claude Code**:

- **Switchable API Profiles**: Save multiple endpoint, API key (masked in UI), and model presets per agent, plus a built-in **`Official`** profile that cleanly restores default endpoints. Import your currently active setup and switch in one click from the app or system tray:
  - **Claude Code**: Manages `ANTHROPIC_BASE_URL`, `ANTHROPIC_AUTH_TOKEN` / `ANTHROPIC_API_KEY`, and default / Opus / Sonnet / Haiku model overrides inside `~/.claude/settings.json`.
  - **Codex CLI**: Manages `model`, `model_provider`, and `[model_providers.sshui]` (`base_url`, `wire_api`, `experimental_bearer_token`) inside `~/.codex/config.toml` without touching `auth.json`.
- **Structured Settings**: Configure Codex model, reasoning effort, approval policy, and sandbox mode; manage Claude Code model, default permission mode, and `allow` / `deny` / `ask` rules.
- **Instruction & Extension Files**: Built-in Markdown editor for Codex (`AGENTS.md`, `AGENTS.override.md`, `prompts/`, `skills/`) and Claude Code (`CLAUDE.md`, `agents/`, `commands/`, `output-styles/`, `skills/`).
- **Raw Config Editor**: Edit `config.toml` / `settings.json` directly in Monaco with syntax validation and automatic `.sshui-bak` backups.

### 5. Developer Toolchains & Mirrors

> **GitHub** is enabled by default; all other tool pages can be toggled in **Settings → Advanced**.

| Module | Managed Files / CLIs | Capabilities |
|---|---|---|
| **GitHub** | `gh`, `git`, `~/.ssh/known_hosts` | Browser Device Flow `gh` login/logout, global Git identity & proxy with live connectivity test, official SSH host-key trust & `ssh -T` verification |
| **npm** | `~/.npmrc` | Registry mirror speed tests & switching, proxy & `strict-ssl`, `@scope:registry`, per-registry tokens, `npm whoami` verification |
| **Python (pip)** | `pip.ini` / `pip.conf` | Primary index mirror speed tests, `extra-index-url`, `trusted-host`, proxy, and timeout |
| **Rust** | `~/.cargo/config.toml`, `credentials.toml`, `rustup` | crates.io mirror switching, installed toolchains overview, Cargo proxy & registry token, `rustup` mirror inspection/editing (write on Windows) |
| **Go** | `go/env` | `go env` overview; configure `GOPROXY` (with speed tests), `GOSUMDB`, `GOPRIVATE`, and `GOTOOLCHAIN` |
| **Docker** | `~/.docker/config.json`, `daemon.json` | Inspect logged-in registries across credential helpers, login/logout, speed-test and edit `registry-mirrors` |

### 6. Windows System Utilities (Windows Only · Settings → Advanced)

- **Environment Variables & PATH**: Edit `HKCU\Environment` user variables (with masked secret values) and view system variables read-only; visual `PATH` editor with reordering, expanded-path broken-directory detection, and deduplication; automatic snapshots in `~/.ssh-at/env-backups/` before changes, `WM_SETTINGCHANGE` broadcast, and quick launch for the native Windows dialog.
- **WSL Manager**: View installed distributions (WSL 1/2 version, default flag, base path), set the default distribution, visually edit 15 `[wsl2]` and `[experimental]` options in `%USERPROFILE%\.wslconfig`, and run `wsl --shutdown` in one click.

### 7. Interface & Experience

- Neutral design system built on MUI 6 with Geist / Geist Mono variable fonts and custom light/dark Monaco themes.
- **Light / Dark / System** theme modes, switchable from the sidebar footer.
- **English / 简体中文** localization with automatic system language detection.

---

## Platform Support

| Module | Windows | macOS | Linux |
|---|:---:|:---:|:---:|
| SSH Hosts / Keys / Config Editor / Backups | ✅ | ✅ | ✅ |
| System Hosts Schemes & On-Demand Elevation | ✅ (UAC) | ✅ (Admin Prompt) | ✅ (`pkexec`) |
| Proxy Profiles (`git`, `npm`, `pip`, `Cargo`, `Claude Code`) | ✅ | ✅ | ✅ |
| Proxy Profiles (User Env & System Proxy) | ✅ | — | — |
| Visual sing-box Config Editor | ✅ | ✅ | ✅ |
| Codex CLI / Claude Code & API Profiles | ✅ | ✅ | ✅ |
| GitHub / npm / pip / Go / Docker | ✅ | ✅ | ✅ |
| Rust (Cargo mirror & token / `rustup` mirror write) | ✅ / ✅ | ✅ / Read-only | ✅ / Read-only |
| Environment Variables & PATH / WSL | ✅ | — | — |
| System Tray Quick Switching | ✅ | ✅ (Hides Dock when minimized) | ✅ (Requires tray support) |

---

## Installation

### Download Pre-built Binaries

Download the latest release from [GitHub Releases](https://github.com/tionmon/sshui/releases) (each build includes a corresponding `-sha256sum.txt` file):

- **Windows (x64)**: `.msi` installer
- **macOS**: Separate `.dmg` installers for **Apple Silicon (`aarch64`)** and **Intel (`x86_64`)**
- **Linux (x64)**: `.AppImage` or `.deb`

### Build from Source

#### Prerequisites

- **Node.js**: 20+ (CI uses 24)
- **pnpm**: 9+
- **Rust**: 1.88+
- **Platform dependencies**:
  - **Windows**: WebView2 (usually pre-installed on Windows 10/11) and OpenSSH Client (`ssh-keygen`)
  - **macOS**: Xcode Command Line Tools
  - **Linux (Ubuntu/Debian)**:
    ```bash
    sudo apt-get update
    sudo apt-get install -y \
      libwebkit2gtk-4.1-dev \
      libgtk-3-dev \
      libayatana-appindicator3-dev \
      librsvg2-dev \
      patchelf
    ```

#### Build & Development Commands

```bash
# Clone the repository
git clone https://github.com/tionmon/sshui.git
cd sshui

# Install frontend dependencies
pnpm install

# Run in desktop development mode (do not open the Vite URL directly in a browser)
pnpm tauri dev

# Build production installers
pnpm tauri build

# Run Rust workspace tests
cargo test --workspace
```

Build outputs are generated under the workspace root:
- **Windows**: `target/release/bundle/msi/*.msi` (and `nsis/*.exe`)
- **macOS**: `target/release/bundle/macos/SSHUI.app` and `target/release/bundle/dmg/*.dmg`
- **Linux**: `target/release/bundle/appimage/*.AppImage` and `target/release/bundle/deb/*.deb`

---

## Quick Start

1. **Core SSH & Hosts**: Start immediately with **Hosts**, **SSH Keys**, **Config Editor**, **Hosts File**, and **Backups**. On first open, your current system `hosts` file is automatically saved as the `Default` scheme.
2. **Enable Optional Modules**: Open **Settings → Advanced** and toggle the tools you use (`sing-box`, `Codex CLI`, `Claude Code`, `npm`, `Rust`, `WSL`, etc.). Each tool displays whether it is currently detected on your machine.
3. **Switch from the System Tray**: Once you save schemes or profiles under **Hosts File**, **Proxy**, **Claude Code**, or **Codex CLI**, click the system tray icon to switch profiles instantly without opening the main window.
4. **Edit sing-box Configs Safely**: Open any `config.json` (or create a new one) in the **sing-box** page, edit nodes/groups/rules visually, then review the diff and run `sing-box check` before writing to disk.

---

## Local Data & Project Architecture

### Local Data Directory (`~/.ssh-at/`)

SSHUI runs entirely locally and never uploads your configurations or credentials. Application data is stored under `~/.ssh-at/` (accessible via **Settings → Open Config Directory**):

| Path | Purpose |
|---|---|
| `~/.ssh-at/settings.json` | Preferences, backup settings, and sidebar module toggles |
| `~/.ssh-at/backups/` | Automatic timestamped backups of `~/.ssh/config` |
| `~/.ssh-at/creds/` | SSH key pairs generated by SSHUI |
| `~/.ssh-at/hosts-schemes.json` | Saved system `hosts` schemes and active scheme ID |
| `~/.ssh-at/hosts-backups/` | Automatic backups taken before writing the system `hosts` file |
| `~/.ssh-at/proxy-profiles.json` | Saved proxy profiles and selected sync targets |
| `~/.ssh-at/agent-profiles.json` | Saved Codex CLI and Claude Code API profiles |
| `~/.ssh-at/singbox.json` | Recent `sing-box` files, custom CLI path, and hidden/disabled node metadata |
| `~/.ssh-at/env-backups/` | Automatic snapshots of Windows user environment variables before edits |

> **Security note**: `agent-profiles.json`, `proxy-profiles.json`, `singbox.json`, and `env-backups/` may store plaintext API keys, proxy passwords, or node credentials locally. Keep your user profile directory properly protected and never commit these files to public repositories.

### Project Structure & Stack

```text
sshui/
├── src/                      # React 19 + TypeScript + MUI 6 + Monaco Editor + i18next frontend
│   ├── api/                  # Typed Tauri IPC bindings
│   ├── components/           # Shared UI and agents / devtools / singbox components
│   ├── lib/singbox/          # sing-box parser, format-preserving serializer, link importer, ref tracker & validator
│   └── pages/                # Feature pages
├── src-tauri/                # Tauri 2 app entry, system tray, and Rust command modules
└── crates/
    ├── ssh-at-core/          # SSH config parser, CRUD, and key scanner/generator
    └── ssh-at-storage/       # SSH config backup and restore storage crate
```

---

## Acknowledgements & License

- Originally forked from [baerwang/ssh-at](https://github.com/baerwang/ssh-at) (Apache-2.0); independently maintained and substantially redesigned and expanded by [tionmon](https://github.com/tionmon).
- Visual style inspired by [Storage UI](https://github.com/hahahumble/storageui).
- Licensed under the [Apache License 2.0](./LICENSE).
