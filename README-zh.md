# SSHUI

[English](./README.md)

[![Release](https://img.shields.io/github/v/release/tionmon/sshui?style=flat-square)](https://github.com/tionmon/sshui/releases)
[![License](https://img.shields.io/badge/license-Apache--2.0-blue?style=flat-square)](./LICENSE)
[![Platform](https://img.shields.io/badge/platform-Windows%20%7C%20macOS%20%7C%20Linux-lightgrey?style=flat-square)](#平台支持)

**SSHUI** 是一款基于 **Tauri 2 + Rust + React** 构建的跨平台原生桌面应用，面向开发者的**本地配置与环境管理工作台**。

它从 SSH 主机与密钥管理出发，逐步演进为覆盖 **SSH 配置、系统 Hosts、全局代理、sing-box 配置编辑、AI 编程助手（Codex CLI / Claude Code）、主流开发工具链镜像源以及 Windows 环境与 WSL 配置** 的一站式本地工具，并通过系统托盘实现高频配置的一键切换。

---

## 设计理念

- **直改原生配置，零锁定**：直接读写 `~/.ssh/config`、系统 `hosts`、`~/.npmrc`、`~/.cargo/config.toml`、`~/.codex/config.toml`、`~/.claude/settings.json` 与 `sing-box` `config.json` 等标准文件，尽可能保留原有注释、键顺序与排版格式。
- **按需启用，无侵入检测**：默认侧边栏保持精简，扩展工具可在 **设置 → 高级** 中按需显示或隐藏；工具状态仅通过扫描 `PATH` 与已知安装目录判断，未安装的工具不会读取或启动任何进程。
- **安全可回溯的变更流**：写入关键配置前自动生成时间戳备份或 `.sshui-bak` 备份；修改系统 `hosts` 时仅在必要时请求管理员权限（UAC / macOS 授权 / `pkexec`）；`sing-box` 支持保存前 Diff 审阅、外部修改检测与 `sing-box check` 校验。
- **系统托盘快切与单实例**：关闭窗口默认最小化到托盘（macOS 同步自动隐藏 Dock 图标），再次启动自动唤起已有窗口不产生重复图标；托盘菜单可一键切换 **Hosts 方案**、**代理方案** 及 **Claude Code / Codex API 预设**。

---

## 核心功能

### 1. SSH 与系统 Hosts（核心管理 · 默认开启）

- **SSH 主机管理**：可视化增删改查与**一键复制** `~/.ssh/config` 主机条目，支持搜索、**密钥认证与无密钥密码/默认认证**、跳转机（`ProxyJump`）、SOCKS5 / 自定义 `ProxyCommand`、连接超时/保活/压缩、`IdentitiesOnly`、`ForwardAgent`、旧 RSA 算法兼容、本地/远程/动态端口转发（`-L` / `-R` / `-D`）与自定义选项。
- **SSH 配置编辑器**：集成离线内置 Monaco Editor 实时语法高亮直接编辑 `~/.ssh/config`，支持 `Ctrl+S` 快捷保存、解析校验与重置回退。
- **SSH 密钥管理**：扫描 `~/.ssh/` 与 `~/.ssh-at/creds/` 中的私钥；生成 `Ed25519`、`RSA`（2048/4096）、`ECDSA` 密钥对；查看 SHA-256 指纹、一键复制公钥、带确认删除。
- **自动备份与恢复**：每次保存或恢复 `~/.ssh/config` 前自动创建时间戳快照（默认保留最近 10 份，可在设置中调整），随时预览与一键恢复。
- **系统 Hosts 多方案**：带自定义语法高亮编辑系统 `hosts`，创建/复制/重命名多套方案（如开发、测试、屏蔽规则）；一键应用到系统时自动按需提权、备份原文件并刷新 DNS 缓存，自动检测系统文件是否被外部改动，并支持托盘快切。

### 2. 全局代理方案（默认开启）

- 保存多套代理配置（支持 `http`、`https`、`socks5`、`socks5h` 与 `no_proxy`）以及内置 **`Direct`（直连无代理）** 预设，支持内置连通性测速。
- **一键同步至最多 7 个目标**（可自由勾选参与同步的目标，逐项反馈应用状态与一致性）：
  - 全平台：`git`（全局代理）、`npm`（`~/.npmrc`）、`pip`（`pip.ini` / `pip.conf`）、`Cargo`（`~/.cargo/config.toml`）、`Claude Code`（`~/.claude/settings.json`）
  - Windows 专属：用户环境变量（`HTTP_PROXY` / `HTTPS_PROXY` / `NO_PROXY`）、Windows 系统手动代理（WinINet）
- 创建至少 1 个代理预设后，自动出现在系统托盘菜单中支持一键切换。

### 3. sing-box 可视化配置编辑器（设置 → 高级中开启）

无需手写 JSON 即可安全维护任意 `sing-box` `config.json`：

- **节点管理**：覆盖 15 种常见协议的表单编辑（`shadowsocks`、`vmess`、`vless`、`trojan`、`hysteria2`、`tuic`、`anytls`、`hysteria`、`shadowtls`、`socks`、`http`、`ssh`、`wireguard` 及内置 `direct` / `block`），支持 TLS / Reality / uTLS 指纹与 `ws` / `grpc` / `http` / `httpupgrade` / `quic` 传输层；未知协议与未知字段均原样保留。
- **离线导入**：支持粘贴分享链接（`ss://`、`vmess://`、`vless://`、`trojan://`、`hysteria2://` / `hy2://`、`tuic://`、`anytls://`、`socks*://`、`wireguard://`）、Base64 订阅文本或 JSON 配置片段，自动指纹去重并加入目标分组。
- **中转链、隐藏与停用**：可视化配置与预览 `detour` 中转链路并自动防环路，支持“通过中转复制节点”；节点可**隐藏**（仅移出所有分组，记住原分组随时恢复）或**停用**（移出配置文件暂存于 SSHUI 侧边元数据中，不污染原配置）。
- **分组、规则集与路由规则**：可视化编辑 `selector` / `urltest` 分组（支持正则筛选成员）；支持 17 种路由匹配条件、sing-box 1.11+ 规则动作（`route` / `reject` / `hijack-dns` / `sniff` / `resolve`）、5 种一键快捷规则，以及 18 套内置 SagerNet 规则集预设（自动复用配置内现有镜像前缀及多标签 `{tag}` 模板）。
- **可靠保存机制**：重命名与删除自动联动更新全配置引用并提供影响预览；实时静态校验；支持 100 步撤销/重做（`Ctrl+Z` / `Ctrl+Y`）；写回时尽量只改变动部分以保留原有格式与注释；保存前展示 **Monaco Diff 对比**、调用本机 `sing-box check` 校验、检测外部文件冲突并自动保留 `.sshui-bak` 备份。

> **说明**：SSHUI 仅提供 `sing-box` 配置文件编辑与 `sing-box check` 校验，不负责启动/托管代理内核进程，也不会主动请求远程订阅 URL。

### 4. AI 编程助手（设置 → 高级中开启）

同时支持 **Codex CLI** 与 **Claude Code**：

- **多套 API 方案一键切换**：为每个助手保存多套自定义端点、API Key（列表脱敏展示）与模型配置，内置不可删除的 **`Official`** 官方预设；支持一键导入当前生效配置，并在应用内或系统托盘中快速切换：
  - **Claude Code**：管理 `~/.claude/settings.json` 中的 `ANTHROPIC_BASE_URL`、`ANTHROPIC_AUTH_TOKEN` / `ANTHROPIC_API_KEY` 及主/Opus/Sonnet/Haiku 模型覆盖。
  - **Codex CLI**：管理 `~/.codex/config.toml` 中的 `model`、`model_provider` 与 `[model_providers.sshui]`（`base_url`、`wire_api`、`experimental_bearer_token`），不修改 `auth.json`。
- **结构化参数配置**：管理 Codex 的模型、推理强度（`model_reasoning_effort`）、审批策略与沙箱模式，以及 Claude Code 的模型、默认权限模式与 `allow` / `deny` / `ask` 规则列表。
- **指令与扩展文件编辑**：内置 Markdown 编辑器管理 Codex 的 `AGENTS.md`、`AGENTS.override.md`、`prompts/`、`skills/`，以及 Claude Code 的 `CLAUDE.md`、`agents/`、`commands/`、`output-styles/`、`skills/`。
- **原始配置编辑**：集成 Monaco 直接编辑 `config.toml` / `settings.json`（带语法校验与 `.sshui-bak` 自动备份）。

### 5. 开发工具链与镜像源

> **GitHub** 默认开启，其余模块可在 **设置 → 高级** 中按需开启。

| 模块 | 管理的文件 / 工具 | 主要能力 |
|---|---|---|
| **GitHub** | `gh` CLI、`git`、`~/.ssh/known_hosts` | `gh` 浏览器设备码登录/登出、Git 全局身份与代理配置及端到端测速、拉取官方 SSH Host Keys 一键信任与 `ssh -T` 连通测试 |
| **npm** | `~/.npmrc` | 镜像源测速与切换、代理与 `strict-ssl`、作用域源（`@scope:registry`）、按仓库 Token 管理与 `npm whoami` 校验 |
| **Python (pip)** | `pip.ini` / `pip.conf` | 主镜像源测速切换、附加源（`extra-index-url`）、`trusted-host`、代理与超时设置 |
| **Rust** | `~/.cargo/config.toml`、`credentials.toml`、`rustup` | crates.io 镜像切换、工具链列表查看、Cargo 代理与 Token 管理、查看/编辑 `rustup` 镜像（写入仅 Windows） |
| **Go** | `go/env` | 查看 `go env` 基础路径，配置 `GOPROXY`（含测速）、`GOSUMDB`、`GOPRIVATE`、`GOTOOLCHAIN` |
| **Docker** | `~/.docker/config.json`、`daemon.json` | 查看各凭证助手已登录仓库、登录/登出镜像仓库、测速并编辑 `registry-mirrors` 镜像加速列表 |

### 6. Windows 系统工具（仅 Windows · 设置 → 高级中开启）

- **环境变量与 PATH**：编辑 `HKCU\Environment` 用户变量（敏感键值自动遮罩）并只读查看系统变量；独立 `PATH` 编辑器支持条目重排、展开路径并检测失效目录、自动去重；每次变更前自动生成快照到 `~/.ssh-at/env-backups/` 并广播 `WM_SETTINGCHANGE`；支持一键打开 Windows 原生环境变量弹窗。
- **WSL 管理**：读取已安装发行版（WSL 1/2 状态、默认项与安装路径）、切换默认发行版、可视化编辑 `%USERPROFILE%\.wslconfig`（覆盖 `[wsl2]` 与 `[experimental]` 共 15 项资源/网络/内存回收配置）以及一键执行 `wsl --shutdown`。

### 7. 界面与体验

- 基于 MUI 6 与 Geist / Geist Mono 可变字体的简洁中性视觉系统，配套自定义浅色 / 深色 Monaco 主题。
- **浅色 / 深色 / 跟随系统** 三种主题模式，可在侧边栏底部一键循环切换。
- **简体中文 / English** 双语界面，自动识别系统语言并支持实时切换。

---

## 平台支持

| 功能模块 | Windows | macOS | Linux |
|---|:---:|:---:|:---:|
| SSH 主机 / 密钥 / 配置编辑 / 自动备份 | ✅ | ✅ | ✅ |
| 系统 Hosts 多方案与按需提权 | ✅（UAC） | ✅（系统授权弹窗） | ✅（`pkexec`） |
| 全局代理（`git` / `npm` / `pip` / `Cargo` / `Claude Code`） | ✅ | ✅ | ✅ |
| 全局代理（用户环境变量 & 系统代理） | ✅ | — | — |
| sing-box 可视化配置编辑器 | ✅ | ✅ | ✅ |
| Codex CLI / Claude Code 管理与 API 方案切换 | ✅ | ✅ | ✅ |
| GitHub / npm / pip / Go / Docker | ✅ | ✅ | ✅ |
| Rust（Cargo 镜像与凭证 / `rustup` 镜像写入） | ✅ / ✅ | ✅ / 仅只读 | ✅ / 仅只读 |
| 环境变量与 PATH / WSL 管理 | ✅ | — | — |
| 系统托盘快捷切换 | ✅ | ✅（最小化隐藏 Dock） | ✅（需桌面托盘支持） |

---

## 安装

### 下载预编译安装包

前往 [GitHub Releases](https://github.com/tionmon/sshui/releases) 下载对应平台安装包（各平台均提供对应的 `-sha256sum.txt` 校验文件）：

- **Windows (x64)**：`.msi` 安装程序
- **macOS**：提供 **Apple Silicon (`aarch64`)** 与 **Intel (`x86_64`)** 独立 `.dmg` 安装包
- **Linux (x64)**：`.AppImage` 或 `.deb`

### 从源码构建

#### 环境要求

- **Node.js**：20+（CI 使用 24）
- **pnpm**：9+
- **Rust**：1.88+
- **系统依赖**：
  - **Windows**：WebView2（Windows 10/11 通常已预装）、OpenSSH Client（提供 `ssh-keygen`）
  - **macOS**：Xcode Command Line Tools
  - **Linux (Ubuntu/Debian)**：
    ```bash
    sudo apt-get update
    sudo apt-get install -y \
      libwebkit2gtk-4.1-dev \
      libgtk-3-dev \
      libayatana-appindicator3-dev \
      librsvg2-dev \
      patchelf
    ```

#### 构建与开发命令

```bash
# 克隆仓库
git clone https://github.com/tionmon/sshui.git
cd sshui

# 安装前端依赖
pnpm install

# 启动桌面端开发模式（请勿直接在浏览器访问 Vite 端口）
pnpm tauri dev

# 构建生产安装包
pnpm tauri build

# 运行 Rust 工作区单元测试
cargo test --workspace
```

构建产物位于工作区根目录下：
- **Windows**：`target/release/bundle/msi/*.msi`（以及 `nsis/*.exe`）
- **macOS**：`target/release/bundle/macos/SSHUI.app` 与 `target/release/bundle/dmg/*.dmg`
- **Linux**：`target/release/bundle/appimage/*.AppImage` 与 `target/release/bundle/deb/*.deb`

---

## 快速上手

1. **核心 SSH 与 Hosts 管理**：启动后即可在侧边栏使用 **主机**、**SSH 密钥**、**配置编辑器**、**Hosts 文件** 与 **备份**。新建 Hosts 方案时会自动将当前系统 `hosts` 保存为 `Default` 方案。
2. **按需开启扩展模块**：进入 **设置 → 高级**，勾选需要使用的工具（如 `sing-box`、`Codex CLI`、`Claude Code`、`npm`、`Rust`、`WSL` 等），侧边栏会立即显示对应入口并标注本机是否已安装。
3. **托盘一键切换**：在 **代理**、**Hosts 文件**、**Claude Code** 或 **Codex CLI** 页面保存常用方案后，点击系统托盘图标即可随时切换，界面状态会实时同步。
4. **安全编辑 sing-box 配置**：在 **sing-box** 页面打开任意 `config.json`（或新建配置），可视化增改节点/分组/规则后，点击审阅保存，查看 Diff 并通过 `sing-box check` 校验后再写入磁盘。

---

## 本地数据与项目结构

### 本地数据目录（`~/.ssh-at/`）

SSHUI 为纯本地应用，不会向任何自建服务器上传配置或凭证。应用自有数据均保存在用户目录下的 `~/.ssh-at/`（可在 **设置 → 打开配置目录** 快速访问）：

| 路径 | 用途 |
|---|---|
| `~/.ssh-at/settings.json` | 界面偏好、备份策略与侧边栏模块开关 |
| `~/.ssh-at/backups/` | `~/.ssh/config` 自动时间戳备份 |
| `~/.ssh-at/creds/` | 通过 SSHUI 新生成的 SSH 密钥对 |
| `~/.ssh-at/hosts-schemes.json` | 系统 Hosts 多套方案与当前激活项 |
| `~/.ssh-at/hosts-backups/` | 修改系统 `hosts` 前的自动历史备份 |
| `~/.ssh-at/proxy-profiles.json` | 全局代理预设与勾选的同步目标 |
| `~/.ssh-at/agent-profiles.json` | Codex CLI 与 Claude Code API 方案预设 |
| `~/.ssh-at/singbox.json` | `sing-box` 最近文件记录、自定义 CLI 路径与隐藏/停用节点元数据 |
| `~/.ssh-at/env-backups/` | Windows 用户环境变量变更前的自动快照 |

> **安全提示**：`agent-profiles.json`、`proxy-profiles.json`、`singbox.json` 与 `env-backups/` 可能包含本地明文 API Key、代理密码或节点凭证，请妥善保管本地用户目录权限，切勿同步至公开仓库。

### 项目结构与技术栈

```text
sshui/
├── src/                      # React 19 + TypeScript + MUI 6 + Monaco Editor + i18next 前端
│   ├── api/                  # Tauri IPC 类型化封装
│   ├── components/           # 通用组件、agents / devtools / singbox 专属组件
│   ├── lib/singbox/          # sing-box 解析、保格式序列化、链接导入、引用追踪与校验引擎
│   └── pages/                # 各功能模块页面
├── src-tauri/                # Tauri 2 应用入口、系统托盘与各业务 Rust 命令模块
└── crates/
    ├── ssh-at-core/          # SSH 配置解析、CRUD 与密钥扫描/生成核心库
    └── ssh-at-storage/       # SSH 配置备份与恢复存储模块
```

---

## 致谢与开源协议

- 本项目最初派生自 [baerwang/ssh-at](https://github.com/baerwang/ssh-at)（Apache-2.0），现由 [tionmon](https://github.com/tionmon) 独立维护，并完成了界面重设计与多模块功能重构扩展。
- 界面中性设计风格参考自 [Storage UI](https://github.com/hahahumble/storageui)。
- 本项目基于 [Apache License 2.0](./LICENSE) 开源。
