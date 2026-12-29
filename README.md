# RimeFlow · 流韵输入法

> 让输入自由流转。

[中文](#中文) | [English](#english)

## 中文

RimeFlow（流韵输入法）是一套基于 Rime 生态的现代化、开源、跨平台输入法。项目在保留
librime、输入方案、用户词库和扩展机制的同时，为目标平台提供原生输入体验、私有设备组、
端到端加密剪贴板同步和用户词库同步。

### 当前状态

当前处于 **Phase 1 / Phase 2 同步能力落地与验证阶段**（Phase 0 基础验证已完成）。

- 已创建主仓库与三个独立 Fork，并通过 Git Submodule 固定上游发布版本。
- 三端已统一锁定官方 librime `1.19.0`（commit `49c36d6d1b63...`），并在统一版本上完成
  Weasel、Squirrel、Trime 原版构建验证；Windows 11 实机另完成 Weasel 本地构建、固定签名、
  安装、真实 TSF 输入（`nihao`→`你好`）、卸载与官方 0.18.0 恢复；macOS 另完成固定签名
  universal PKG 构建、arm64 启动、隔离目录 Rime 部署和官方 Squirrel 共存安装。
- macOS 已提供可选的 `RIMEFLOW_BUILD=1` 独立标识开发构建：`RimeFlow.app` 使用独立
  Bundle ID、输入源、`RimeFlow_Connection` 和 `~/Library/RimeFlow` 数据目录，并禁用上游
  Sparkle 更新源；已完成固定签名 universal PKG、本地化、安装脚本、隔离 Rime 部署和
  `/Library/Input Methods/RimeFlow.app` 系统安装。输入源列表需注销并重新登录后刷新，
  启用 RimeFlow 输入源与真实输入仍待验收。
- `rimeflow-protocol`、`rimeflow-sync-core` 与 Hono/SQLite 服务端已实现协议 v1：
  设备注册、一次性邀请配对、设备列表/撤销、端到端加密信封、离线队列、ACK 游标和
  WebSocket 实时转发。群主通过 `MemberCertificate`（Ed25519 签名）为成员设备签发并校验
  成员证书，服务端在配对确认、设备列表与持久化中记录 `member_cert` 并执行 `owner_only`
  权限校验（仅群主可创建邀请、确认加入请求与撤销设备）。
- Rust Sync Core 提供状态机 C ABI（`rimeflow_client_*`）与 Android JNI；已可构建
  macOS arm64/x86_64 通用 `.a`/`.dylib`，Swift 探针完成 arm64 静态/动态运行态与 x86_64
  链接验证，动态库使用 `@rpath` 安装名。`packages` 的 `cargo fmt`、`cargo clippy -D warnings`、
  `cargo test` 及 `server` 的 `typecheck`、测试与构建均已通过。
- Android 已接入 JNI、ZXing 扫码配对与同步界面。P1-A 安全加固已完成：敏感同步状态
  （身份私钥、token、`ClientState`、配对邀请与加入尝试）迁移到 Android Keystore 加密存储
  （AES-GCM；API 21–22 采用 Keystore RSA 包裹 AES 密钥的兼容路径），云备份与设备迁移明确
  排除这些凭据；Release 禁用 `usesCleartextTraffic`，仅 Debug 构建允许明文开发调试。
  针对 `armeabi-v7a` 等 32 位 Android（API < 24）的 librime-lua `fseeko`/`ftello` 编译冲突，
  已在不修改 librime 核心源码的前提下于 `Rime.cmake` 为该目标追加 `_FILE_OFFSET_BITS=32`。
  `spotlessApply`、`RimeFlowStoreTest` 单元测试与 `arm64-v8a` Debug APK 构建已实测通过。
- macOS 已新增 `RimeFlowSyncCore` / `RimeFlowSyncManager` / `RimeFlowSyncStore` /
  `RimeFlowSyncUI` 并接入 Squirrel 菜单「RimeFlow 同步」与启动/部署生命周期：使用
  Keychain 持久化 `ClientState`，`URLSession`/`URLSessionWebSocketTask` 负责 HTTP、重连、
  pending 拉取与 ACK，`NSPasteboard.changeCount` 低频轮询和加解密均在独立工作队列执行，
  不进入 IMK 输入线程；子菜单提供添加设备（二维码/配对链接与公钥核对）、设备列表与撤销、
  剪贴板历史、自动写入开关（默认关闭）和状态/重连入口。已使用 Xcode 27.3 通过
  `RIMEFLOW_BUILD=1 ARCHS="arm64 x86_64"` 干净 Release 构建、`make package` 与
  `make archive` 固定签名打包（`RimeFlow Stable Signing`，非 ad-hoc）并通过
  `verify-macos-app.sh`、内嵌 universal `librimeflow_sync_core.dylib` 与 `--help` 启动冒烟；
  打包目标已修复为每次强制重签，`RIMEFLOW_BUILD=1` 缺少签名身份时会直接失败。当前新包
  未安装到系统输入法目录，真实安装后的 IMK 输入/候选延迟回归与 Keychain 升级继承仍待验证。
- Windows 侧已准备同步服务草稿文件（WinHTTP/WebSocket、DPAPI、剪贴板监听与托盘入口设想），
  但尚未接入 `WeaselServer` 工程与托盘菜单、未编译验证；Windows 主机当前离线，P0-B 顺延到
  下次开机后继续实施与联测。
- `scripts/pair-desktop.py` 可为桌面端配对生成二维码/配对链接（依赖 `qrcode` 等，见
  `scripts/pair-desktop-requirements.txt`）。
- 已建立 Docker Compose、初始化/校验脚本和 GitHub Actions 工作流。
- 已提供 macOS/Windows/Android 固定自签名身份工具；macOS 采用与 SayMint 相同的固定证书
  方案，已完成真实 Squirrel.app 重签、DR 稳定性、完整签名构建和 signed CI
  `52251136673`（独立标识 signed CI `52329148171` 同样通过）；Windows 11 已生成固定证书
  并完成 Weasel 二进制与安装包签名、安装、
  TSF 输入、卸载和恢复，signed CI `52324039182` 已通过且其签名安装包在 Windows 11 实机
  完成安装/TSF/卸载/官方恢复复验。macOS/Windows 生产证书均已配置 GitHub Secrets；
  Android Release 签名接入待完成。
- 同步采用本地优先、自托管盲中继设计：跨互联网实时同步可使用用户自己的 VPS、NAS 或家庭
  服务器，不强制官方中心云，不上传原始按键或未授权输入内容。
- Phase 1/2 的配对、加密、WebSocket 同步、剪贴板历史、防回环与撤销主链路已在核心、服务端
  与 Android 自动化测试中覆盖；三端跨设备实机联调、Windows 客户端接入、Phase 3 词库同步
  （含 `librime 1.19.0 .userdb.txt` 快照交叉合并）仍待完成。
- Windows/Android 构建物仍用于验证上游原版构建；macOS 独立标识包已安装但还需重新登录后
  验证输入源启用与升级，Windows 独立标识共存/SmartScreen 与重启持久化仍待验证
  （Windows 主机 2026-12-28 夜间关机，待下次开机补验）。任何 Phase 0 构建物都不得作为
  正式版本发布。

详细状态与验证证据见 [开发任务清单](docs/roadmap.md)、[测试说明](docs/testing.md) 和
[技术验证结果](docs/phase-0-report.md)。

### 仓库规划

| 仓库 | 用途 |
| --- | --- |
| `rimeflow` | 主仓库、公共模块、服务端、文档和 CI |
| `rimeflow-weasel` | Windows 客户端，基于 `rime/weasel` |
| `rimeflow-squirrel` | macOS 客户端，基于 `rime/squirrel` |
| `rimeflow-trime` | Android 客户端，基于 `osfans/trime` |

三个客户端是独立 GitHub Fork，各自保留 `origin`（RimeFlow Fork）和 `upstream`（官方上游）。
主仓库只记录固定的子模块 commit。详见 [仓库管理方案](docs/repository-management.md)。

### 快速开始

```sh
git clone --recurse-submodules git@github.com:tianwening/rimeflow.git
cd rimeflow
sh scripts/bootstrap.sh
sh scripts/check-environment.sh
```

公共模块测试：

```sh
cargo test --manifest-path packages/Cargo.toml --workspace
pnpm --dir server install --frozen-lockfile
pnpm --dir server test
pnpm --dir server build
```

服务端本地运行：

```sh
pnpm --dir server dev
```

Docker Compose 部署占位：

```sh
docker compose config
docker compose up --build
```

服务端提供 `/healthz`、`/readyz`、`/api/v1/meta`、设备注册/列表/撤销、配对邀请与确认、
消息提交/拉取/ACK、同步状态以及 `/ws` WebSocket（详见 [同步协议](docs/sync-protocol.md)）。

### 文档

- [产品需求](docs/product-requirements.md)
- [总体架构](docs/architecture.md)
- [仓库管理](docs/repository-management.md)
- [上游同步](docs/upstream-sync.md)
- [Android 底座选型](docs/android-selection.md)
- [同步协议](docs/sync-protocol.md)
- [安全设计](docs/security-design.md)
- [剪贴板同步](docs/clipboard-sync.md)
- [词库与词频同步](docs/rime-dictionary-sync.md)
- [构建指南](docs/build-guide.md)
- [签名与发布](docs/signing-and-release.md)
- [安装与卸载](docs/install-uninstall.md)
- [服务端部署](docs/deployment.md)
- [测试](docs/testing.md)
- [Phase 0 技术验证报告](docs/phase-0-report.md)
- [许可证](docs/licensing.md)
- [第三方软件与数据声明](THIRD_PARTY_NOTICES.md)
- [许可与来源记录](licenses/README.md)
- [雾凇拼音集成与九键适配](docs/rime-ice.md)
- [输入方案独立更新机制](docs/rime-resource-updates.md)
- [语音输入方案](docs/voice-input-plan.md)
- [路线图](docs/roadmap.md)

### 许可证

主仓库原创代码默认采用 Apache-2.0；服务端包采用 AGPL-3.0-only；三个客户端 Fork
分别保留上游 GPL-3.0 许可证和版权声明。内置雾凇拼音的 GPLv3 正文、第三方署名及源码
提供说明保存在 `licenses/rime-ice/`，完整汇总见
[THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md)。详见
[docs/licensing.md](docs/licensing.md)。

---

## English

RimeFlow is a modern, open-source, cross-platform Rime input method with end-to-end
encrypted clipboard and dictionary sync, private device pairing, and self-hosting support.

### Project Status

The project is currently in **Phase 1 / Phase 2 sync delivery and validation** (Phase 0
foundation validation is complete).

- The main repository and three upstream forks are created; client revisions are pinned
  as Git submodules.
- All three clients are pinned to the same official stable librime `1.19.0` release, and
  upstream client builds pass in CI on that unified version. Windows 11 also completed a
  local Weasel build, fixed signing, installation, live TSF input (`nihao` → `你好`),
  uninstall, and restoration of official 0.18.0. macOS also passes a local Xcode 27.3
  fixed-signed universal PKG build, arm64 smoke run, and isolated Rime deployment.
- macOS also has an optional `RIMEFLOW_BUILD=1` isolated development build (`RimeFlow.app`)
  with its own Bundle ID, input sources, connection name, and `~/Library/RimeFlow` data
  directory. Its fixed-signed universal PKG, localization, install script, isolated Rime
  deployment, and `/Library/Input Methods/RimeFlow.app` installation were verified while
  retaining the official Squirrel app. Input-source activation waits for the user to
  log out and back in.
- `rimeflow-protocol`, `rimeflow-sync-core`, and the Hono/SQLite server implement protocol
  v1: device registration, one-time invite pairing, device listing/revocation, E2E
  encrypted envelopes, offline queues, ACK cursors, and WebSocket relay. The group owner
  issues and verifies Ed25519 `MemberCertificate`s for joining devices; the server persists
  `member_cert`, returns it in device listings, and enforces `owner_only` for invite
  creation, pairing confirmation, and device revocation.
- Rust sync-core exposes a stateful C ABI (`rimeflow_client_*`) and Android JNI, and builds
  universal macOS arm64/x86_64 `.a`/`.dylib` artifacts with an `@rpath` install name. Rust
  `cargo fmt`, `cargo clippy -D warnings`, `cargo test`, plus server typecheck/tests/build
  pass in this iteration.
- Android integrates JNI, ZXing QR pairing, and sync UI. P1-A hardening migrates sensitive
  sync state (identity keys, token, `ClientState`, pairing invite/attempt data) to Android
  Keystore-encrypted storage (AES-GCM, with an RSA-wrapped AES fallback on API 21–22), excludes
  those credentials from cloud backup and device transfer, and disables cleartext traffic in
  Release builds (Debug-only manifest overlay for local development). A client-side
  `_FILE_OFFSET_BITS=32` CMake option handles the 32-bit `armeabi-v7a` librime-lua
  `fseeko`/`ftello` compile conflict without touching librime core. `spotlessApply`, the
  `RimeFlowStoreTest` unit test, and the `arm64-v8a` Debug APK build pass locally; physical
  device testing remains pending.
- macOS adds `RimeFlowSyncCore` / `RimeFlowSyncManager` / `RimeFlowSyncStore` /
  `RimeFlowSyncUI` wired into the Squirrel menu (“RimeFlow 同步”) and app lifecycle: Keychain
  state persistence, `URLSession`/`URLSessionWebSocketTask` transport with reconnect,
  pending fetch and ACK, and `NSPasteboard.changeCount` polling/decryption on a dedicated
  worker queue off the IMK input thread. The submenu covers pairing (QR/link with public-key
  approval), device list/revocation, clipboard history, default-off auto-write, and
  status/reconnect. A clean Xcode 27.3 `RIMEFLOW_BUILD=1 ARCHS="arm64 x86_64"` Release build
  and fixed-signed `make package`/`make archive` pass with `RimeFlow Stable Signing`
  (non-ad-hoc); `verify-macos-app.sh`, the embedded universal `librimeflow_sync_core.dylib`,
  and a `--help` launch smoke test pass. Packaging now forces re-signing on every run and
  fails fast when a `RIMEFLOW_BUILD=1` package has no signing identity. The new package was
  not installed into the system input-method directory; installed-app IMK
  input/candidate latency regression and Keychain upgrade inheritance remain unverified.
- Windows contains draft sync service files (WinHTTP/WebSocket, DPAPI, clipboard listener,
  tray integration design) that are not yet wired into `WeaselServer`, compiled, or tested;
  the Windows host is offline and P0-B resumes on next boot.
- Docker Compose, repository scripts, and GitHub Actions workflows are present.
- Stable self-signed identity tools exist for macOS, Windows, and Android. macOS uses a
  SayMint-style fixed certificate, passes signed Squirrel CI (`52251136673`), and has
  completed local signed builds; the isolated RimeFlow identity build also passed signed
  CI (`52329148171`). Windows 11 generated a fixed certificate, signed Weasel
  binaries and installer, completed install/TSF-input/uninstall/restore, configured GitHub
  Secrets, and passed signed CI (`52324039182`); that CI-signed installer was also verified
  on Windows 11 for install, TSF input, uninstall, and official restore. Android release
  signing remains pending.
- Sync is designed local-first with a self-hosted blind relay (VPS, NAS, or home server);
  an official central cloud and raw keystroke upload are not required.
- Pairing, encryption, WebSocket sync, clipboard history, loop suppression, and revocation
  are implemented in the core, server, and Android client with automated test coverage.
  Cross-device live testing, Windows client integration, and Phase 3 dictionary sync
  (including `librime 1.19.0 .userdb.txt` snapshot cross-merge) remain pending.
- Phase 0 build artifacts are validation outputs, not production releases. Windows and
  Android packages still validate upstream builds; the installed macOS package still needs
  a re-login for input-source activation, and Windows still needs SmartScreen, reboot, and
  independent-identity coexistence verification (the Windows host was shut down on the
  evening of 2026-12-28; those checks resume on next boot).

The project intentionally preserves the upstream input engines and native input-method
integration. librime is not forked or modified; the unified 1.19.0 pin uses small
client-side build compatibility shims where needed.

See the Chinese documentation under [`docs/`](docs) for architecture, security, build,
deployment, licensing, and the detailed roadmap.

Third-party notices and bundled license texts are recorded in
[`THIRD_PARTY_NOTICES.md`](THIRD_PARTY_NOTICES.md) and [`licenses/`](licenses).
